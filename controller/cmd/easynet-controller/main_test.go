package main

import (
	"bytes"
	"context"
	"crypto/ed25519"
	"crypto/rand"
	"errors"
	"github.com/EasyIndie/EasyNet/controller/internal/inventory"
	"github.com/EasyIndie/EasyNet/controller/internal/sshtransport"
	"golang.org/x/crypto/ssh"
	"golang.org/x/crypto/ssh/agent"
	"io"
	"net"
	"os"
	"os/exec"
	"path/filepath"
	"runtime"
	"strconv"
	"strings"
	"sync"
	"sync/atomic"
	"testing"
	"time"
)

// m3CLIFixture drives the actual CLI service and real inventory, SSH and agent
// protocols in this process. It never invokes a shell or reads ambient keys.
func m3CLIFixture(t *testing.T) ([]string, *atomic.Int32, *atomic.Int32) {
	t.Helper()
	if runtime.GOOS != "darwin" || runtime.GOARCH != "arm64" || os.Getuid() == 0 {
		t.Skip("qualified only ordinary-user darwin/arm64")
	}
	base, e := os.MkdirTemp("/private/tmp", "easynet-m3-")
	if e != nil {
		t.Fatal(e)
	}
	t.Cleanup(func() { _ = os.RemoveAll(base) })
	if e = os.Chmod(base, 0700); e != nil {
		t.Fatal(e)
	}
	key := func() (ed25519.PrivateKey, ssh.Signer) {
		_, k, e := ed25519.GenerateKey(rand.Reader)
		if e != nil {
			t.Fatal(e)
		}
		s, e := ssh.NewSignerFromKey(k)
		if e != nil {
			t.Fatal(e)
		}
		return k, s
	}
	private, clientKey := key()
	_, hostKey := key()
	ring := agent.NewKeyring()
	if e = ring.Add(agent.AddedKey{PrivateKey: private, Comment: "fixture only"}); e != nil {
		t.Fatal(e)
	}
	socket := filepath.Join(base, "agent.sock")
	al, e := net.Listen("unix", socket)
	if e != nil {
		t.Fatal(e)
	}
	if e = os.Chmod(socket, 0600); e != nil {
		t.Fatal(e)
	}
	sl, e := net.Listen("tcp", "127.0.0.1:0")
	if e != nil {
		t.Fatal(e)
	}
	var mu sync.Mutex
	var conns []net.Conn
	var wg sync.WaitGroup
	network, execs := new(atomic.Int32), new(atomic.Int32)
	serve := func(l net.Listener, handler func(net.Conn)) {
		wg.Add(1)
		go func() {
			defer wg.Done()
			for {
				c, e := l.Accept()
				if e != nil {
					return
				}
				mu.Lock()
				conns = append(conns, c)
				mu.Unlock()
				wg.Add(1)
				go func() {
					defer wg.Done()
					defer c.Close()
					_ = c.SetDeadline(time.Now().Add(3 * time.Second))
					handler(c)
				}()
			}
		}()
	}
	serve(al, func(c net.Conn) { _ = agent.ServeAgent(ring, c) })
	serve(sl, func(c net.Conn) {
		network.Add(1)
		config := &ssh.ServerConfig{PublicKeyCallback: func(_ ssh.ConnMetadata, k ssh.PublicKey) (*ssh.Permissions, error) {
			if !bytes.Equal(k.Marshal(), clientKey.PublicKey().Marshal()) {
				return nil, sshtransport.Credential
			}
			return nil, nil
		}}
		config.AddHostKey(hostKey)
		conn, channels, requests, e := ssh.NewServerConn(c, config)
		if e != nil {
			return
		}
		defer conn.Close()
		done := make(chan struct{})
		go func() {
			defer close(done)
			for r := range requests {
				_ = r.Reply(false, nil)
			}
		}()
		defer func() { _ = conn.Close(); <-done }()
		for ch := range channels {
			if ch.ChannelType() != "session" {
				_ = ch.Reject(ssh.Prohibited, "fixture")
				continue
			}
			channel, reqs, e := ch.Accept()
			if e != nil {
				return
			}
			for r := range reqs {
				var command struct{ Command string }
				if r.Type != "exec" || ssh.Unmarshal(r.Payload, &command) != nil || command.Command != sshtransport.FixedCommand {
					_ = r.Reply(false, nil)
					continue
				}
				execs.Add(1)
				_ = r.Reply(true, nil)
				_, _ = io.WriteString(channel, "1001\n")
				_, _ = channel.SendRequest("exit-status", false, ssh.Marshal(struct{ Status uint32 }{0}))
				_ = channel.Close()
			}
		}
	})
	t.Cleanup(func() {
		_ = al.Close()
		_ = sl.Close()
		mu.Lock()
		for _, c := range conns {
			_ = c.Close()
		}
		mu.Unlock()
		wg.Wait()
	})
	state := filepath.Join(base, "state")
	if _, e = inventory.Init(state); e != nil {
		t.Fatal(e)
	}
	target := inventory.Target{ID: "fixture", Kind: "ExistingServer", SSH: inventory.SSH{Host: "127.0.0.1", Port: sl.Addr().(*net.TCPAddr).Port, User: "fixture"}, CredentialRef: "cred_fixture", Privilege: inventory.Privilege{Mode: "effective-root"}}
	if _, e = inventory.Mutate(state, "add", target.ID, target, 0); e != nil {
		t.Fatal(e)
	}
	args := []string{"--state-dir", state, "ssh", "probe", "fixture", "--expected-generation", "1", "--credential-ref", "cred_fixture", "--expected-host-key-sha256", ssh.FingerprintSHA256(hostKey.PublicKey()), "--confirm-host-key", "--agent-socket", socket, "--agent-key-sha256", ssh.FingerprintSHA256(clientKey.PublicKey()), "--allow-agent-confirmation"}
	return args, network, execs
}

func TestM3CLIRealInventoryProbeAndObserve(t *testing.T) {
	args, network, execs := m3CLIFixture(t)
	before, e := os.ReadFile(filepath.Join(args[1], "inventory.db"))
	if e != nil {
		t.Fatal(e)
	}
	var out, errOut bytes.Buffer
	if code := runInput(args, strings.NewReader(""), &out, &errOut); code != 0 {
		t.Fatal(code, errOut.String())
	}
	if out.String() != "{\"targetId\":\"fixture\",\"generation\":1,\"status\":\"success\",\"uid\":1001}\n" || network.Load() != 1 || execs.Load() != 1 {
		t.Fatal(out.String(), network.Load(), execs.Load())
	}
	out.Reset()
	errOut.Reset()
	observe := []string{"--state-dir", args[1], "ssh", "observe", "fixture", "--expected-generation", "1"}
	if code := runInput(observe, strings.NewReader(""), &out, &errOut); code != 0 || !strings.Contains(out.String(), "observed-untrusted") {
		t.Fatal(code, errOut.String())
	}
	if network.Load() != 2 || execs.Load() != 1 {
		t.Fatal("observe authenticated or executed")
	}
	after, e := os.ReadFile(filepath.Join(args[1], "inventory.db"))
	if e != nil || !bytes.Equal(before, after) {
		t.Fatal("SSH changed inventory", e)
	}
}

type m3FailedOutput struct{}

func (m3FailedOutput) Write([]byte) (int, error) { return 0, io.ErrClosedPipe }
func TestM3ProbeOutputFailureIsUnknownWithoutReplay(t *testing.T) {
	args, _, execs := m3CLIFixture(t)
	var errOut bytes.Buffer
	if code := runInput(args, strings.NewReader(""), m3FailedOutput{}, &errOut); code != 1 || errOut.String() != "probe-outcome-unknown\n" || execs.Load() != 1 {
		t.Fatal(code, errOut.String(), execs.Load())
	}
}
func TestM3SnapshotBindingSurvivesLaterInventoryChange(t *testing.T) {
	args, network, execs := m3CLIFixture(t)
	target, e := sshtransport.Bind(args[1], "fixture", 1, time.Second)
	if e != nil {
		t.Fatal(e)
	}
	changed := target.Target
	changed.SSH.Port = 1
	changed.CredentialRef = "cred_later"
	if _, e := inventory.Mutate(args[1], "update", changed.ID, changed, 1); e != nil {
		t.Fatal(e)
	}
	result, e := sshtransport.Probe(context.Background(), sshtransport.ProbeRequest{
		Target: target, CredentialRef: args[8], ExpectedHostKeySHA256: args[10], ConfirmHostKey: true,
		AgentSocket: args[13], AgentKeySHA256: args[15], AllowAgentConfirmation: true,
	})
	if e != nil || result.Generation != 1 || result.UID != 1001 || network.Load() != 1 || execs.Load() != 1 {
		t.Fatal(result, e)
	}
	if _, e := sshtransport.Bind(args[1], "fixture", 1, time.Second); e != sshtransport.Conflict {
		t.Fatal(e)
	}
}
func TestM3CLIRejectsBeforeNetwork(t *testing.T) {
	args, network, execs := m3CLIFixture(t)
	cases := [][]string{
		args[:len(args)-1], append(append([]string{}, args...), "--confirm-host-key"), append(append([]string{}, args...), "--unknown", "x"), append(append([]string{}, args...), "extra"),
	}
	for _, pair := range [][2]string{{"--expected-generation", "2"}, {"--credential-ref", "cred_other"}, {"--expected-host-key-sha256", "bad"}, {"--timeout", "0s"}} {
		copyArgs := append([]string{}, args...)
		found := false
		for i, v := range copyArgs {
			if v == pair[0] {
				copyArgs[i+1] = pair[1]
				found = true
				break
			}
		}
		if !found {
			copyArgs = append(copyArgs, pair[0], pair[1])
		}
		cases = append(cases, copyArgs)
	}
	for i, input := range cases {
		var out, errOut bytes.Buffer
		if code := runInput(input, strings.NewReader(""), &out, &errOut); code == 0 || out.Len() != 0 {
			t.Fatal(strconv.Itoa(i), code, out.String())
		}
	}
	if network.Load() != 0 || execs.Load() != 0 {
		t.Fatal("invalid CLI request contacted peer")
	}
}

type failingWriter struct{}

func (failingWriter) Write([]byte) (int, error) {
	return 0, errors.New("private writer failure")
}

func TestVersion(t *testing.T) {
	want, err := os.ReadFile(filepath.Join("testdata", "version.txt"))
	if err != nil {
		t.Fatal("read version fixture")
	}
	var out, errOut bytes.Buffer
	if code := run([]string{"--version"}, &out, &errOut); code != 0 {
		t.Fatalf("exit = %d, want 0", code)
	}
	if !bytes.Equal(out.Bytes(), want) {
		t.Fatalf("stdout = %q, want fixture %q", out.Bytes(), want)
	}
	if errOut.Len() != 0 {
		t.Fatalf("stderr = %q, want empty", errOut.String())
	}
}

func TestInvalidArguments(t *testing.T) {
	cases := []struct {
		name string
		args []string
	}{
		{name: "no arguments"},
		{name: "unknown", args: []string{"--unknown"}},
		{name: "extra argument", args: []string{"--version", "extra"}},
	}
	for _, tc := range cases {
		t.Run(tc.name, func(t *testing.T) {
			var out, errOut bytes.Buffer
			if code := run(tc.args, &out, &errOut); code != 2 {
				t.Fatalf("exit = %d, want 2", code)
			}
			if out.Len() != 0 {
				t.Fatalf("stdout = %q, want empty", out.String())
			}
			if errOut.String() != usage {
				t.Fatalf("stderr = %q, want fixed usage %q", errOut.String(), usage)
			}
			for _, arg := range tc.args {
				if arg == "--version" {
					continue
				}
				if bytes.Contains(errOut.Bytes(), []byte(arg)) {
					t.Fatalf("stderr echoed argument %q", arg)
				}
			}
		})
	}
}

func TestVersionOutputFailureIsRedacted(t *testing.T) {
	var errOut bytes.Buffer
	if code := run([]string{"--version"}, failingWriter{}, &errOut); code != 1 {
		t.Fatalf("exit = %d, want 1", code)
	}
	if errOut.Len() != 0 {
		t.Fatalf("stderr = %q, want empty", errOut.String())
	}
}

func TestInventorySyntaxRefusal(t *testing.T) {
	for _, args := range [][]string{
		{"--state-dir", "/not-opened", "target", "add", "--expected-generation", "-1"},
		{"--state-dir", "/not-opened", "target", "add", "--expected-generation", "01"},
		{"--state-dir", "/not-opened", "target", "remove", "alpha", "--expected-generation", "9223372036854775807"},
		{"--state-dir", "/not-opened", "target", "update", "alpha", "--expected-generation", "0"},
	} {
		var out, errOut bytes.Buffer
		code := runInput(args, bytes.NewBufferString(`{"id":"private-input"}`), &out, &errOut)
		if code != 1 || out.Len() != 0 || errOut.String() != "invalid-input\n" {
			t.Fatalf("invalid syntax: %d %q %q", code, out.String(), errOut.String())
		}
	}
}
func TestInventoryCLIAndOutputUnknown(t *testing.T) {
	if runtime.GOOS != "darwin" || runtime.GOARCH != "arm64" {
		t.Skip("qualified inventory platform")
	}
	base, e := os.MkdirTemp("/private/tmp", "easynet-m3-")
	if e != nil {
		t.Fatal(e)
	}
	t.Cleanup(func() { _ = os.RemoveAll(base) })
	path := filepath.Join(base, "state")
	var out, errOut bytes.Buffer
	if code := runInput([]string{"--state-dir", path, "init"}, bytes.NewReader(nil), &out, &errOut); code != 0 || out.String() != `{"schemaVersion":1,"generation":0,"targets":[]}`+"\n" {
		t.Fatalf("init %d %q", code, errOut.String())
	}
	input := `{"id":"alpha","kind":"ExistingServer","ssh":{"host":"example.com","port":22,"user":"root"},"credentialRef":"cred_demo","privilege":{"mode":"effective-root"}}`
	errOut.Reset()
	if code := runInput([]string{"--state-dir", path, "target", "add", "--expected-generation", "0"}, bytes.NewBufferString(input), failingWriter{}, &errOut); code != 1 || errOut.String() != "commit-unknown\n" {
		t.Fatalf("output failure %d %q", code, errOut.String())
	}
	out.Reset()
	errOut.Reset()
	if code := runInput([]string{"--state-dir", path, "target", "list"}, bytes.NewReader(nil), &out, &errOut); code != 0 || !bytes.Contains(out.Bytes(), []byte(`"generation":1`)) || !bytes.Contains(out.Bytes(), []byte(`"id":"alpha"`)) {
		t.Fatal("reconcile committed result", code, errOut.String())
	}
}

func TestClosedPipeMainHelper(t *testing.T) {
	if os.Getenv("EASYNET_INVENTORY_PIPE_HELPER") != "1" {
		return
	}
	os.Args = []string{"easynet-controller", "--state-dir", os.Getenv("EASYNET_INVENTORY_PIPE_PATH"), "init"}
	main()
}
func TestCommittedInitClosedStdoutPipe(t *testing.T) {
	if runtime.GOOS != "darwin" || runtime.GOARCH != "arm64" {
		t.Skip("qualified inventory platform")
	}
	base, e := os.MkdirTemp("/private/tmp", "easynet-m3-")
	if e != nil {
		t.Fatal(e)
	}
	t.Cleanup(func() { _ = os.RemoveAll(base) })
	path := filepath.Join(base, "state")
	reader, writer, e := os.Pipe()
	if e != nil {
		t.Fatal(e)
	}
	defer writer.Close()
	if e = reader.Close(); e != nil {
		t.Fatal(e)
	}
	ctx, cancel := context.WithTimeout(context.Background(), 15*time.Second)
	defer cancel()
	cmd := exec.CommandContext(ctx, os.Args[0], "-test.run=^TestClosedPipeMainHelper$")
	cmd.Env = append(os.Environ(), "EASYNET_INVENTORY_PIPE_HELPER=1", "EASYNET_INVENTORY_PIPE_PATH="+path)
	var stderr bytes.Buffer
	cmd.Stderr = &stderr
	cmd.Stdout = writer
	e = cmd.Run()
	exit, ok := e.(*exec.ExitError)
	if !ok || exit.ExitCode() != 1 || stderr.String() != "commit-unknown\n" {
		t.Fatalf("closed stdout: %v stderr %q", e, stderr.String())
	}
	var out, errOut bytes.Buffer
	if code := runInput([]string{"--state-dir", path, "target", "list"}, bytes.NewReader(nil), &out, &errOut); code != 0 || out.String() != `{"schemaVersion":1,"generation":0,"targets":[]}`+"\n" {
		t.Fatalf("reconcile closed pipe: %d %q %q", code, out.String(), errOut.String())
	}
}
