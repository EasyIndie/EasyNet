package sshtransport

import (
	"bufio"
	"bytes"
	"context"
	"crypto/ecdsa"
	"crypto/ed25519"
	"crypto/elliptic"
	"crypto/rand"
	"encoding/binary"
	"errors"
	"io"
	"net"
	"os"
	"path/filepath"
	"strconv"
	"strings"
	"sync"
	"sync/atomic"
	"testing"
	"time"

	"golang.org/x/crypto/ssh"
	"golang.org/x/crypto/ssh/agent"
)

func memoryKey(t *testing.T) (ed25519.PrivateKey, ssh.Signer) {
	t.Helper()
	_, key, e := ed25519.GenerateKey(rand.Reader)
	if e != nil {
		t.Fatal(e)
	}
	signer, e := ssh.NewSignerFromKey(key)
	if e != nil {
		t.Fatal(e)
	}
	return key, signer
}

// Every listener and connection belongs to this test. Cleanup closes I/O and
// joins all fixture workers; no system sshd, shell, key file or agent is used.
type wireFixture struct {
	listener                                                  net.Listener
	mu                                                        sync.Mutex
	connections                                               []net.Conn
	wg                                                        sync.WaitGroup
	accepted, none, queries, authenticated, execs, prohibited atomic.Int32
	globalRefused, reverseRefused                             atomic.Int32
	command                                                   atomic.Value
	target                                                    TargetSnapshot
	host                                                      ssh.Signer
	mode, stdout, stderr                                      string
	stage                                                     chan struct{}
	stageOnce                                                 sync.Once
	authDone                                                  chan struct{}
}

func newSSHFixture(t *testing.T, key ssh.PublicKey, mode, stdout, stderr string) *wireFixture {
	t.Helper()
	if !supported() {
		t.Skip("qualified only darwin/arm64")
	}
	_, host := memoryKey(t)
	if mode == "unsupported-host" {
		private, e := ecdsa.GenerateKey(elliptic.P256(), rand.Reader)
		if e != nil {
			t.Fatal(e)
		}
		host, e = ssh.NewSignerFromKey(private)
		if e != nil {
			t.Fatal(e)
		}
	}
	l, e := net.Listen("tcp", "127.0.0.1:0")
	if e != nil {
		t.Fatal(e)
	}
	f := &wireFixture{listener: l, host: host, mode: mode, stdout: stdout, stderr: stderr, target: sampleTarget(), stage: make(chan struct{}), authDone: make(chan struct{})}
	f.target.Target.SSH.Port = l.Addr().(*net.TCPAddr).Port
	f.wg.Add(1)
	go func() {
		defer f.wg.Done()
		for {
			c, e := l.Accept()
			if e != nil {
				return
			}
			f.mu.Lock()
			f.connections = append(f.connections, c)
			f.mu.Unlock()
			f.accepted.Add(1)
			f.wg.Add(1)
			go func() { defer f.wg.Done(); defer c.Close(); f.serve(c, key) }()
		}
	}()
	t.Cleanup(func() {
		_ = l.Close()
		f.mu.Lock()
		for _, c := range f.connections {
			_ = c.Close()
		}
		f.mu.Unlock()
		f.wg.Wait()
	})
	return f
}

func (f *wireFixture) serve(c net.Conn, key ssh.PublicKey) {
	if f.mode == "handshake-stall" {
		reader := bufio.NewReaderSize(c, 256)
		identification, err := reader.ReadSlice('\n')
		if err != nil || !bytes.HasPrefix(identification, []byte("SSH-2.0-")) {
			return
		}
		f.stageOnce.Do(func() { close(f.stage) })
		_, _ = io.Copy(io.Discard, reader)
		return
	}
	config := &ssh.ServerConfig{
		AuthLogCallback: func(_ ssh.ConnMetadata, method string, _ error) {
			if method == "none" {
				f.none.Add(1)
			}
		},
		PublicKeyCallback: func(_ ssh.ConnMetadata, offered ssh.PublicKey) (*ssh.Permissions, error) {
			f.queries.Add(1)
			if f.mode == "auth-stall" {
				f.stageOnce.Do(func() { close(f.stage) })
				_, _ = io.Copy(io.Discard, c)
				return nil, errors.New("fixture closed")
			}
			if key == nil || !bytes.Equal(key.Marshal(), offered.Marshal()) {
				return nil, errors.New("fixture refusal")
			}
			return nil, nil
		},
	}
	config.AddHostKey(f.host)
	if f.mode == "no-client-auth" {
		config.NoClientAuth = true
	}
	conn, channels, requests, e := ssh.NewServerConn(c, config)
	if e != nil {
		return
	}
	f.authenticated.Add(1)
	close(f.authDone)
	defer conn.Close()
	// Global requests are forbidden too. One joined worker drains and rejects.
	done := make(chan struct{})
	go func() {
		defer close(done)
		for r := range requests {
			f.prohibited.Add(1)
			_ = r.Reply(false, nil)
		}
	}()
	defer func() { _ = conn.Close(); <-done }()
	if f.mode == "server-initiated" {
		accepted, _, err := conn.SendRequest("fixture-global", true, nil)
		if err != nil || accepted {
			return
		}
		f.globalRefused.Add(1)
		reverse, _, err := conn.OpenChannel("fixture-reverse", nil)
		if err == nil {
			_ = reverse.Close()
			return
		}
		var refused *ssh.OpenChannelError
		if !errors.As(err, &refused) || refused.Reason != ssh.Prohibited {
			return
		}
		f.reverseRefused.Add(1)
	}
	for incoming := range channels {
		if incoming.ChannelType() != "session" {
			f.prohibited.Add(1)
			_ = incoming.Reject(ssh.Prohibited, "fixture")
			continue
		}
		if f.mode == "session-stall" {
			f.stageOnce.Do(func() { close(f.stage) })
			_ = conn.Wait()
			return
		}
		channel, reqs, e := incoming.Accept()
		if e != nil {
			return
		}
		for r := range reqs {
			var command struct{ Command string }
			if r.Type != "exec" || ssh.Unmarshal(r.Payload, &command) != nil || command.Command != FixedCommand {
				f.prohibited.Add(1)
				_ = r.Reply(false, nil)
				continue
			}
			f.execs.Add(1)
			f.command.Store(command.Command)
			if f.mode == "exec-refused" {
				_ = r.Reply(false, nil)
				_ = channel.Close()
				break
			}
			if f.mode == "exec-ack-stall" {
				f.stageOnce.Do(func() { close(f.stage) })
				_ = conn.Wait()
				return
			}
			_ = r.Reply(true, nil)
			if f.mode == "output-stall" {
				f.stageOnce.Do(func() { close(f.stage) })
				_ = conn.Wait()
				return
			}
			if f.mode == "exit-missing" {
				_ = channel.Close()
				break
			}
			_, _ = io.WriteString(channel, f.stdout)
			_, _ = io.WriteString(channel.Stderr(), f.stderr)
			status := uint32(0)
			if f.mode == "exit-failed" {
				status = 1
			}
			payload := ssh.Marshal(struct{ Status uint32 }{status})
			if f.mode == "exit-malformed" {
				payload = []byte{0, 0, 0}
			}
			_, _ = channel.SendRequest("exit-status", false, payload)
			if f.mode == "exit-duplicate" {
				_, _ = channel.SendRequest("exit-status", false, payload)
			}
			_ = channel.Close()
		}
	}
}

type countedAgent struct {
	agent.Agent
	lists, signs atomic.Int32
	signed       atomic.Value
	wrongSigner  atomic.Value
	listOverride atomic.Value
}

func (a *countedAgent) List() ([]*agent.Key, error) {
	a.lists.Add(1)
	if keys := a.listOverride.Load(); keys != nil {
		return keys.([]*agent.Key), nil
	}
	return a.Agent.List()
}
func (a *countedAgent) Sign(key ssh.PublicKey, data []byte) (*ssh.Signature, error) {
	a.signs.Add(1)
	a.signed.Store(ssh.FingerprintSHA256(key))
	if wrong := a.wrongSigner.Load(); wrong != nil {
		return wrong.(ssh.Signer).Sign(rand.Reader, data)
	}
	return a.Agent.Sign(key, data)
}

type agentFixture struct {
	path     string
	counted  *countedAgent
	accepted atomic.Int32
	stage    chan struct{}
}

// The blocking wrapper reads an entire request, then waits for the controller
// to close its owned connection. Thus deadline tests exercise real blocked I/O.
type stallAgent struct {
	net.Conn
	pending *bytes.Reader
	block   byte
	stage   chan struct{}
	once    sync.Once
}

func (s *stallAgent) Read(p []byte) (int, error) {
	if s.pending == nil || s.pending.Len() == 0 {
		var h [4]byte
		if _, e := io.ReadFull(s.Conn, h[:]); e != nil {
			return 0, e
		}
		n := binary.BigEndian.Uint32(h[:])
		if n == 0 || n > 8192 {
			return 0, io.ErrUnexpectedEOF
		}
		b := make([]byte, int(n)+4)
		copy(b, h[:])
		if _, e := io.ReadFull(s.Conn, b[4:]); e != nil {
			return 0, e
		}
		if b[4] == s.block {
			s.once.Do(func() { close(s.stage) })
			_, e := io.Copy(io.Discard, s.Conn)
			if e == nil {
				e = io.EOF
			}
			return 0, e
		}
		s.pending = bytes.NewReader(b)
	}
	return s.pending.Read(p)
}
func newAgentFixture(t *testing.T, keys []ed25519.PrivateKey, locked bool, block byte) *agentFixture {
	t.Helper()
	base, e := os.MkdirTemp("/private/tmp", "easynet-m3-")
	if e != nil {
		t.Fatal(e)
	}
	t.Cleanup(func() { _ = os.RemoveAll(base) })
	if e = os.Chmod(base, 0700); e != nil {
		t.Fatal(e)
	}
	f := &agentFixture{path: filepath.Join(base, "agent.sock"), stage: make(chan struct{})}
	ring := agent.NewKeyring()
	for _, key := range keys {
		if e = ring.Add(agent.AddedKey{PrivateKey: key, Comment: "private fixture comment"}); e != nil {
			t.Fatal(e)
		}
	}
	if locked {
		if e = ring.Lock([]byte("fixture-lock")); e != nil {
			t.Fatal(e)
		}
	}
	f.counted = &countedAgent{Agent: ring}
	l, e := net.Listen("unix", f.path)
	if e != nil {
		t.Fatal(e)
	}
	if e = os.Chmod(f.path, 0600); e != nil {
		t.Fatal(e)
	}
	var mu sync.Mutex
	var connections []net.Conn
	var wg sync.WaitGroup
	wg.Add(1)
	go func() {
		defer wg.Done()
		for {
			c, e := l.Accept()
			if e != nil {
				return
			}
			mu.Lock()
			connections = append(connections, c)
			mu.Unlock()
			f.accepted.Add(1)
			wg.Add(1)
			go func() {
				defer wg.Done()
				defer c.Close()
				if block != 0 {
					_ = agent.ServeAgent(f.counted, &stallAgent{Conn: c, block: block, stage: f.stage})
				} else {
					_ = agent.ServeAgent(f.counted, c)
				}
			}()
		}
	}()
	t.Cleanup(func() {
		_ = l.Close()
		mu.Lock()
		for _, c := range connections {
			_ = c.Close()
		}
		mu.Unlock()
		wg.Wait()
	})
	return f
}
func fixtureRequest(f *wireFixture, a *agentFixture, key ssh.PublicKey) ProbeRequest {
	return ProbeRequest{Target: f.target, CredentialRef: f.target.Target.CredentialRef, ExpectedHostKeySHA256: ssh.FingerprintSHA256(f.host.PublicKey()), ConfirmHostKey: true, AgentSocket: a.path, AgentKeySHA256: ssh.FingerprintSHA256(key), AllowAgentConfirmation: true}
}
func TestRealObserveStopsBeforeUserauth(t *testing.T) {
	_, key := memoryKey(t)
	f := newSSHFixture(t, key.PublicKey(), "", "0\n", "")
	result, e := Observe(context.Background(), f.target)
	if e != nil || result.Status != "observed-untrusted" || result.Fingerprint != ssh.FingerprintSHA256(f.host.PublicKey()) || result.Generation != 7 {
		t.Fatalf("%+v %v", result, e)
	}
	if f.none.Load() != 0 || f.queries.Load() != 0 || f.authenticated.Load() != 0 || f.execs.Load() != 0 {
		t.Fatal("observation crossed userauth")
	}
}
func TestRealProbeOnlySelectedKeyAndFixedExec(t *testing.T) {
	private, key := memoryKey(t)
	other, _ := memoryKey(t)
	a := newAgentFixture(t, []ed25519.PrivateKey{other, private}, false, 0)
	f := newSSHFixture(t, key.PublicKey(), "", "1001\n", "")
	r := fixtureRequest(f, a, key.PublicKey())
	result, e := Probe(context.Background(), r)
	if e != nil || result.UID != 1001 || result.Status != "success" || result.TargetID != "fixture" || result.Generation != 7 {
		t.Fatalf("%+v %v", result, e)
	}
	if a.accepted.Load() != 1 || a.counted.lists.Load() != 1 || a.counted.signs.Load() != 1 || a.counted.signed.Load() != r.AgentKeySHA256 || f.authenticated.Load() != 1 || f.execs.Load() != 1 || f.prohibited.Load() != 0 || f.command.Load() != FixedCommand {
		t.Fatal("unexpected authentication or request effects")
	}
}
func TestProbeRejectsServerInitiatedRequestsAndChannels(t *testing.T) {
	private, key := memoryKey(t)
	a := newAgentFixture(t, []ed25519.PrivateKey{private}, false, 0)
	f := newSSHFixture(t, key.PublicKey(), "server-initiated", "1001\n", "")
	result, err := Probe(context.Background(), fixtureRequest(f, a, key.PublicKey()))
	if err != nil || result.UID != 1001 || result.Status != "success" {
		t.Fatal(result, err)
	}
	if f.globalRefused.Load() != 1 || f.reverseRefused.Load() != 1 || f.execs.Load() != 1 || f.prohibited.Load() != 0 {
		t.Fatal("server requests were not refused before one fixed exec")
	}
}
func TestPinMismatchNeverContactsAgent(t *testing.T) {
	private, key := memoryKey(t)
	a := newAgentFixture(t, []ed25519.PrivateKey{private}, false, 0)
	f := newSSHFixture(t, key.PublicKey(), "", "0\n", "")
	_, other := memoryKey(t)
	r := fixtureRequest(f, a, key.PublicKey())
	r.ExpectedHostKeySHA256 = ssh.FingerprintSHA256(other.PublicKey())
	if _, e := Probe(context.Background(), r); e != HostMismatch {
		t.Fatal(e)
	}
	if a.accepted.Load() != 0 || a.counted.lists.Load() != 0 || a.counted.signs.Load() != 0 || f.none.Load() != 0 || f.queries.Load() != 0 {
		t.Fatal("mismatch crossed trust boundary")
	}
}
func TestUnsupportedHostKeyNeverAuthenticates(t *testing.T) {
	private, key := memoryKey(t)
	a := newAgentFixture(t, []ed25519.PrivateKey{private}, false, 0)
	f := newSSHFixture(t, key.PublicKey(), "unsupported-host", "0\n", "")
	if _, e := Observe(context.Background(), f.target); e != UnsupportedHost {
		t.Fatal(e)
	}
	if _, e := Probe(context.Background(), fixtureRequest(f, a, key.PublicKey())); e != UnsupportedHost {
		t.Fatal(e)
	}
	if a.accepted.Load() != 0 || f.none.Load() != 0 || f.execs.Load() != 0 {
		t.Fatal("unsupported host reached auth")
	}
}
func TestNoClientAuthCannotBypassSelectedCredential(t *testing.T) {
	private, key := memoryKey(t)
	a := newAgentFixture(t, []ed25519.PrivateKey{private}, false, 0)
	f := newSSHFixture(t, key.PublicKey(), "no-client-auth", "0\n", "")
	if _, e := Probe(context.Background(), fixtureRequest(f, a, key.PublicKey())); e != Credential {
		t.Fatal(e)
	}
	select {
	case <-f.authDone:
	case <-time.After(time.Second):
		t.Fatal("fixture did not finish none authentication")
	}
	if f.authenticated.Load() != 1 || a.accepted.Load() != 0 || a.counted.signs.Load() != 0 || f.execs.Load() != 0 {
		t.Fatal("none authentication bypassed explicit credential")
	}
}
func TestRealAgentWrongSignatureCannotAuthenticate(t *testing.T) {
	private, key := memoryKey(t)
	_, wrong := memoryKey(t)
	a := newAgentFixture(t, []ed25519.PrivateKey{private}, false, 0)
	a.counted.wrongSigner.Store(wrong)
	f := newSSHFixture(t, key.PublicKey(), "", "0\n", "")
	if _, e := Probe(context.Background(), fixtureRequest(f, a, key.PublicKey())); e != Credential {
		t.Fatal(e)
	}
	if a.counted.signs.Load() != 1 || f.authenticated.Load() != 0 || f.execs.Load() != 0 {
		t.Fatal("agent wrong-key signature authenticated or executed")
	}
}
func TestRealAgentRejectsAmbiguousAndUnsupportedSelection(t *testing.T) {
	for _, unsupported := range []bool{false, true} {
		t.Run(strconv.FormatBool(unsupported), func(t *testing.T) {
			private, key := memoryKey(t)
			a := newAgentFixture(t, []ed25519.PrivateKey{private}, false, 0)
			selected := key.PublicKey()
			if unsupported {
				other, e := ecdsa.GenerateKey(elliptic.P256(), rand.Reader)
				if e != nil {
					t.Fatal(e)
				}
				selected, e = ssh.NewPublicKey(&other.PublicKey)
				if e != nil {
					t.Fatal(e)
				}
			}
			identity := &agent.Key{Format: selected.Type(), Blob: selected.Marshal(), Comment: "fixture private comment"}
			keys := []*agent.Key{identity}
			if !unsupported {
				keys = append(keys, identity)
			}
			a.counted.listOverride.Store(keys)
			f := newSSHFixture(t, key.PublicKey(), "", "0\n", "")
			r := fixtureRequest(f, a, selected)
			if _, e := Probe(context.Background(), r); e != Credential {
				t.Fatal(e)
			}
			if a.counted.signs.Load() != 0 || f.execs.Load() != 0 {
				t.Fatal("invalid selection signed or executed")
			}
		})
	}
}
func TestUnavailableAgentKeyFailsClosed(t *testing.T) {
	for _, mode := range []string{"empty", "locked", "missing", "refused", "unsafe-socket", "unsafe-parent", "symlink", "not-socket"} {
		t.Run(mode, func(t *testing.T) {
			private, key := memoryKey(t)
			other, otherKey := memoryKey(t)
			keys := []ed25519.PrivateKey{private}
			if mode == "empty" {
				keys = nil
			}
			a := newAgentFixture(t, keys, mode == "locked", 0)
			f := newSSHFixture(t, key.PublicKey(), "", "0\n", "")
			r := fixtureRequest(f, a, key.PublicKey())
			want := error(Credential)
			switch mode {
			case "missing":
				r.AgentKeySHA256 = ssh.FingerprintSHA256(otherKey.PublicKey())
			case "refused":
				_ = other
				f = newSSHFixture(t, otherKey.PublicKey(), "", "0\n", "")
				r = fixtureRequest(f, a, key.PublicKey())
			case "unsafe-socket":
				if e := os.Chmod(a.path, 0660); e != nil {
					t.Fatal(e)
				}
				want = UnsafeSocket
			case "unsafe-parent":
				if e := os.Chmod(filepath.Dir(a.path), 0755); e != nil {
					t.Fatal(e)
				}
				want = UnsafeSocket
			case "symlink":
				link := filepath.Join(filepath.Dir(a.path), "link")
				if e := os.Symlink(a.path, link); e != nil {
					t.Fatal(e)
				}
				r.AgentSocket = link
				want = UnsafeSocket
			case "not-socket":
				file := filepath.Join(filepath.Dir(a.path), "file")
				if e := os.WriteFile(file, []byte("fixture"), 0600); e != nil {
					t.Fatal(e)
				}
				r.AgentSocket = file
				want = UnsafeSocket
			}
			if _, e := Probe(context.Background(), r); e != want {
				t.Fatal(e, want)
			}
			if f.execs.Load() != 0 || f.authenticated.Load() != 0 {
				t.Fatal("credential refusal executed")
			}
		})
	}
}
func TestProbeOutputAndDispatchUncertainty(t *testing.T) {
	for _, tc := range []struct{ name, mode, out, err string }{
		{"overflow", "", strings.Repeat("x", 4097), ""}, {"combined-overflow", "", strings.Repeat("x", 2049), strings.Repeat("e", 2048)},
		{"stderr", "", "0\n", "warning"}, {"noncanonical", "", "01\n", ""}, {"extra-line", "", "0\n1\n", ""},
		{"exit-failed", "exit-failed", "0\n", ""}, {"exit-missing", "exit-missing", "0\n", ""},
		{"exec-refused", "exec-refused", "", ""},
		{"exit-malformed", "exit-malformed", "0\n", ""}, {"exit-duplicate", "exit-duplicate", "0\n", ""},
	} {
		t.Run(tc.name, func(t *testing.T) {
			private, key := memoryKey(t)
			a := newAgentFixture(t, []ed25519.PrivateKey{private}, false, 0)
			f := newSSHFixture(t, key.PublicKey(), tc.mode, tc.out, tc.err)
			r := fixtureRequest(f, a, key.PublicKey())
			r.Target.Timeout = time.Second
			if _, e := Probe(context.Background(), r); e != Unknown {
				t.Fatal(e)
			}
			if f.execs.Load() != 1 {
				t.Fatal("fixed exec count", f.execs.Load())
			}
		})
	}
}
func TestBlockedIOHasAbsoluteDeadlineAndCancel(t *testing.T) {
	for _, stage := range []string{"handshake-stall", "agent-list", "agent-sign", "auth-stall", "session-stall", "exec-ack-stall", "output-stall"} {
		for _, cancelled := range []bool{false, true} {
			t.Run(stage+"-cancel-"+strconv.FormatBool(cancelled), func(t *testing.T) {
				private, key := memoryKey(t)
				block := byte(0)
				if stage == "agent-list" {
					block = 11
				}
				if stage == "agent-sign" {
					block = 13
				}
				a := newAgentFixture(t, []ed25519.PrivateKey{private}, false, block)
				f := newSSHFixture(t, key.PublicKey(), stage, "0\n", "")
				r := fixtureRequest(f, a, key.PublicKey())
				r.Target.Timeout = 250 * time.Millisecond
				reached := f.stage
				if block != 0 {
					reached = a.stage
				}
				ctx, cancel := context.WithCancel(context.Background())
				defer cancel()
				done := make(chan struct{})
				if cancelled {
					r.Target.Timeout = 2 * time.Second
					go func() {
						defer close(done)
						select {
						case <-reached:
							cancel()
						case <-ctx.Done():
						}
					}()
				} else {
					close(done)
				}
				start := time.Now()
				_, e := Probe(ctx, r)
				cancel()
				<-done
				select {
				case <-reached:
				default:
					t.Fatal("fixture never reached blocked stage", stage)
				}
				want := error(Deadline)
				if cancelled {
					want = Cancelled
				}
				if stage == "exec-ack-stall" || stage == "output-stall" {
					want = Unknown
				}
				if e != want {
					t.Fatal(e, want)
				}
				if time.Since(start) > 3*time.Second {
					t.Fatal("operation did not join within bound")
				}
				if f.execs.Load() > 1 {
					t.Fatal("replayed")
				}
			})
		}
	}
}

func TestNilContextRefusesBeforeNetworking(t *testing.T) {
	if _, e := Observe(nil, sampleTarget()); e != Invalid {
		t.Fatal(e)
	}
	if _, e := Probe(nil, ProbeRequest{}); e != Invalid {
		t.Fatal(e)
	}
}
