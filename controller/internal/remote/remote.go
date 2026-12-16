// Package remote runs commands on a user's server over SSH.
//
// Host keys are trusted only through the app's own known_hosts file, which the
// user fills by explicitly confirming a fingerprint (see Trust). Authentication
// uses the user's SSH agent, falling back to unencrypted default key files.
package remote

import (
	"bytes"
	"context"
	"errors"
	"fmt"
	"io"
	"net"
	"os"
	"path/filepath"
	"strconv"
	"strings"
	"time"

	"golang.org/x/crypto/ssh"
	"golang.org/x/crypto/ssh/agent"
	"golang.org/x/crypto/ssh/knownhosts"
)

// Endpoint identifies an SSH server and login user.
type Endpoint struct {
	Host string
	Port int
	User string
}

func (e Endpoint) Addr() string { return net.JoinHostPort(e.Host, strconv.Itoa(e.Port)) }

// ErrUntrusted means the server's host key is not in the app's known_hosts.
var ErrUntrusted = errors.New("host key not trusted yet; run `server trust` first")

// ErrHostKeyChanged means the server presented a different key than the trusted one.
var ErrHostKeyChanged = errors.New("HOST KEY CHANGED: the server key differs from the trusted one; refusing to connect")

const dialTimeout = 15 * time.Second

// Fingerprint returns the OpenSSH SHA256 fingerprint of key.
func Fingerprint(key ssh.PublicKey) string { return ssh.FingerprintSHA256(key) }

type hostKeyCaptured struct{ key ssh.PublicKey }

func (hostKeyCaptured) Error() string { return "host key captured" }

// FetchHostKey connects only far enough to read the server's host key.
func FetchHostKey(ctx context.Context, ep Endpoint) (ssh.PublicKey, error) {
	cfg := &ssh.ClientConfig{
		User: ep.User,
		HostKeyCallback: func(_ string, _ net.Addr, key ssh.PublicKey) error {
			return hostKeyCaptured{key}
		},
		Timeout: dialTimeout,
	}
	conn, err := dial(ctx, ep)
	if err != nil {
		return nil, err
	}
	defer conn.Close()
	_, _, _, err = ssh.NewClientConn(conn, ep.Addr(), cfg)
	var captured hostKeyCaptured
	if errors.As(err, &captured) {
		return captured.key, nil
	}
	if err == nil {
		err = errors.New("server did not present a host key")
	}
	return nil, err
}

// Trust manages the app-owned known_hosts file.
type Trust struct{ Path string }

// Add records key as trusted for ep (appends; does not dedupe).
func (t Trust) Add(ep Endpoint, key ssh.PublicKey) error {
	if err := os.MkdirAll(filepath.Dir(t.Path), 0o700); err != nil {
		return err
	}
	f, err := os.OpenFile(t.Path, os.O_WRONLY|os.O_CREATE|os.O_APPEND, 0o600)
	if err != nil {
		return err
	}
	line := knownhosts.Line([]string{knownhosts.Normalize(ep.Addr())}, key)
	if _, err := fmt.Fprintln(f, line); err != nil {
		f.Close()
		return err
	}
	return f.Close()
}

// Check reports whether key is trusted for ep: nil, ErrUntrusted or ErrHostKeyChanged.
func (t Trust) Check(ep Endpoint, key ssh.PublicKey) error {
	return checkKnownHosts(t.Path, ep, key)
}

func (t Trust) callback() (ssh.HostKeyCallback, error) {
	if _, err := os.Stat(t.Path); errors.Is(err, os.ErrNotExist) {
		return func(string, net.Addr, ssh.PublicKey) error { return ErrUntrusted }, nil
	}
	cb, err := knownhosts.New(t.Path)
	if err != nil {
		return nil, err
	}
	return func(host string, addr net.Addr, key ssh.PublicKey) error {
		return mapKnownHostsErr(cb(host, addr, key))
	}, nil
}

// UserKnownHosts checks ~/.ssh/known_hosts; it is advisory only (shown to the user).
func UserKnownHosts(ep Endpoint, key ssh.PublicKey) error {
	home, err := os.UserHomeDir()
	if err != nil {
		return ErrUntrusted
	}
	return checkKnownHosts(filepath.Join(home, ".ssh", "known_hosts"), ep, key)
}

func checkKnownHosts(path string, ep Endpoint, key ssh.PublicKey) error {
	if _, err := os.Stat(path); err != nil {
		return ErrUntrusted
	}
	cb, err := knownhosts.New(path)
	if err != nil {
		return err
	}
	addr := &net.TCPAddr{IP: net.IPv4zero, Port: ep.Port}
	return mapKnownHostsErr(cb(ep.Addr(), addr, key))
}

func mapKnownHostsErr(err error) error {
	var ke *knownhosts.KeyError
	if errors.As(err, &ke) {
		if len(ke.Want) == 0 {
			return ErrUntrusted
		}
		return ErrHostKeyChanged
	}
	return err
}

// Auth returns SSH auth methods: the agent (SSH_AUTH_SOCK) and unencrypted
// default identity files. The returned hint explains skipped encrypted keys.
func Auth() (methods []ssh.AuthMethod, hint string, closeFn func()) {
	closeFn = func() {}
	if sock := os.Getenv("SSH_AUTH_SOCK"); sock != "" {
		if conn, err := net.Dial("unix", sock); err == nil {
			ag := agent.NewClient(conn)
			if signers, err := ag.Signers(); err == nil && len(signers) > 0 {
				methods = append(methods, ssh.PublicKeysCallback(ag.Signers))
				closeFn = func() { conn.Close() }
			} else {
				conn.Close()
			}
		}
	}
	home, _ := os.UserHomeDir()
	var signers []ssh.Signer
	for _, name := range []string{"id_ed25519", "id_ecdsa", "id_rsa"} {
		data, err := os.ReadFile(filepath.Join(home, ".ssh", name))
		if err != nil {
			continue
		}
		s, err := ssh.ParsePrivateKey(data)
		var missing *ssh.PassphraseMissingError
		if errors.As(err, &missing) {
			hint = "encrypted key ~/.ssh/" + name + " skipped; load it with `ssh-add`"
			continue
		}
		if err == nil {
			signers = append(signers, s)
		}
	}
	if len(signers) > 0 {
		methods = append(methods, ssh.PublicKeys(signers...))
	}
	return methods, hint, closeFn
}

func dial(ctx context.Context, ep Endpoint) (net.Conn, error) {
	d := net.Dialer{Timeout: dialTimeout}
	return d.DialContext(ctx, "tcp", ep.Addr())
}

// Client is an authenticated SSH connection.
type Client struct{ c *ssh.Client }

// Dial connects to ep, trusting only keys in trust.
func Dial(ctx context.Context, ep Endpoint, trust Trust, auth []ssh.AuthMethod) (*Client, error) {
	if len(auth) == 0 {
		return nil, errors.New("no SSH credentials: start ssh-agent and `ssh-add` your key")
	}
	cb, err := trust.callback()
	if err != nil {
		return nil, err
	}
	conn, err := dial(ctx, ep)
	if err != nil {
		return nil, err
	}
	stop := context.AfterFunc(ctx, func() { conn.Close() })
	defer stop()
	cfg := &ssh.ClientConfig{User: ep.User, Auth: auth, HostKeyCallback: cb, Timeout: dialTimeout}
	cc, chans, reqs, err := ssh.NewClientConn(conn, ep.Addr(), cfg)
	if err != nil {
		conn.Close()
		if errors.Is(err, ErrUntrusted) || errors.Is(err, ErrHostKeyChanged) {
			return nil, unwrapKnown(err)
		}
		return nil, err
	}
	return &Client{ssh.NewClient(cc, chans, reqs)}, nil
}

func unwrapKnown(err error) error {
	if errors.Is(err, ErrHostKeyChanged) {
		return ErrHostKeyChanged
	}
	return ErrUntrusted
}

func (c *Client) Close() error { return c.c.Close() }

// Run executes cmd through the login shell. It returns the remote exit code.
// Cancelling ctx closes the session; the remote process may keep running.
func (c *Client) Run(ctx context.Context, cmd string, stdin io.Reader, stdout, stderr io.Writer) (int, error) {
	s, err := c.c.NewSession()
	if err != nil {
		return -1, err
	}
	defer s.Close()
	s.Stdin, s.Stdout, s.Stderr = stdin, stdout, stderr
	if err := s.Start(cmd); err != nil {
		return -1, err
	}
	done := make(chan error, 1)
	go func() { done <- s.Wait() }()
	select {
	case err = <-done:
	case <-ctx.Done():
		_ = s.Signal(ssh.SIGTERM)
		s.Close()
		return -1, ctx.Err()
	}
	if err == nil {
		return 0, nil
	}
	var exit *ssh.ExitError
	if errors.As(err, &exit) {
		return exit.ExitStatus(), nil
	}
	return -1, err
}

// Output runs cmd and returns stdout; a non-zero exit becomes an error with stderr.
func (c *Client) Output(ctx context.Context, cmd string) ([]byte, error) {
	var out, errOut bytes.Buffer
	code, err := c.Run(ctx, cmd, nil, &out, &errOut)
	if err != nil {
		return nil, err
	}
	if code != 0 {
		msg := strings.TrimSpace(errOut.String())
		if len(msg) > 500 {
			msg = msg[:500] + "..."
		}
		return out.Bytes(), fmt.Errorf("remote command exited %d: %s", code, msg)
	}
	return out.Bytes(), nil
}

// Quote returns s as a single POSIX shell word.
func Quote(s string) string { return "'" + strings.ReplaceAll(s, "'", `'\''`) + "'" }

// AsRoot wraps a shell snippet so it runs as root: directly for root logins,
// otherwise through non-interactive sudo.
func AsRoot(useSudo bool, script string) string {
	if !useSudo {
		return "sh -c " + Quote(script)
	}
	return "sudo -n sh -c " + Quote(script)
}
