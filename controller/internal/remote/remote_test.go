package remote

import (
	"bytes"
	"context"
	"crypto/ed25519"
	"crypto/rand"
	"errors"
	"io"
	"net"
	"path/filepath"
	"strconv"
	"strings"
	"testing"
	"time"

	"golang.org/x/crypto/ssh"
)

type handler func(cmd string, stdin io.Reader, stdout, stderr io.Writer) uint32

func newSigner(t *testing.T) ssh.Signer {
	t.Helper()
	_, priv, err := ed25519.GenerateKey(rand.Reader)
	if err != nil {
		t.Fatal(err)
	}
	s, err := ssh.NewSignerFromKey(priv)
	if err != nil {
		t.Fatal(err)
	}
	return s
}

// startServer runs a minimal SSH server on loopback that executes h for each exec request.
func startServer(t *testing.T, host, client ssh.Signer, h handler) Endpoint {
	t.Helper()
	cfg := &ssh.ServerConfig{PublicKeyCallback: func(_ ssh.ConnMetadata, k ssh.PublicKey) (*ssh.Permissions, error) {
		if bytes.Equal(k.Marshal(), client.PublicKey().Marshal()) {
			return nil, nil
		}
		return nil, errors.New("denied")
	}}
	cfg.AddHostKey(host)
	ln, err := net.Listen("tcp", "127.0.0.1:0")
	if err != nil {
		t.Fatal(err)
	}
	t.Cleanup(func() { ln.Close() })
	go func() {
		for {
			conn, err := ln.Accept()
			if err != nil {
				return
			}
			go serve(conn, cfg, h)
		}
	}()
	port, _ := strconv.Atoi(strings.Split(ln.Addr().String(), ":")[1])
	return Endpoint{Host: "127.0.0.1", Port: port, User: "tester"}
}

func serve(conn net.Conn, cfg *ssh.ServerConfig, h handler) {
	_, chans, reqs, err := ssh.NewServerConn(conn, cfg)
	if err != nil {
		conn.Close()
		return
	}
	go ssh.DiscardRequests(reqs)
	for nc := range chans {
		ch, creqs, err := nc.Accept()
		if err != nil {
			continue
		}
		go func() {
			defer ch.Close()
			for req := range creqs {
				if req.Type != "exec" {
					req.Reply(false, nil)
					continue
				}
				var p struct{ Command string }
				ssh.Unmarshal(req.Payload, &p)
				req.Reply(true, nil)
				code := h(p.Command, ch, ch, ch.Stderr())
				ch.SendRequest("exit-status", false, ssh.Marshal(struct{ C uint32 }{code}))
				return
			}
		}()
	}
}

func echo(cmd string, stdin io.Reader, stdout, stderr io.Writer) uint32 {
	switch cmd {
	case "cat":
		io.Copy(stdout, stdin)
		return 0
	case "fail":
		io.WriteString(stderr, "boom")
		return 7
	}
	io.WriteString(stdout, "ran:"+cmd)
	return 0
}

func ctx(t *testing.T) context.Context {
	c, cancel := context.WithTimeout(context.Background(), 10*time.Second)
	t.Cleanup(cancel)
	return c
}

func TestTrustFlowAndRun(t *testing.T) {
	host, client := newSigner(t), newSigner(t)
	ep := startServer(t, host, client, echo)
	trust := Trust{Path: filepath.Join(t.TempDir(), "known_hosts")}
	auth := []ssh.AuthMethod{ssh.PublicKeys(client)}

	if _, err := Dial(ctx(t), ep, trust, auth); !errors.Is(err, ErrUntrusted) {
		t.Fatalf("untrusted dial: got %v", err)
	}
	key, err := FetchHostKey(ctx(t), ep)
	if err != nil {
		t.Fatal(err)
	}
	if Fingerprint(key) != Fingerprint(host.PublicKey()) {
		t.Fatal("fetched wrong host key")
	}
	if err := trust.Check(ep, key); !errors.Is(err, ErrUntrusted) {
		t.Fatalf("check before add: %v", err)
	}
	if err := trust.Add(ep, key); err != nil {
		t.Fatal(err)
	}
	if err := trust.Check(ep, key); err != nil {
		t.Fatalf("check after add: %v", err)
	}
	c, err := Dial(ctx(t), ep, trust, auth)
	if err != nil {
		t.Fatal(err)
	}
	defer c.Close()

	out, err := c.Output(ctx(t), "hello")
	if err != nil || string(out) != "ran:hello" {
		t.Fatalf("output %q %v", out, err)
	}
	var buf bytes.Buffer
	code, err := c.Run(ctx(t), "cat", strings.NewReader("payload"), &buf, io.Discard)
	if err != nil || code != 0 || buf.String() != "payload" {
		t.Fatalf("stdin: %q %d %v", buf.String(), code, err)
	}
	if _, err := c.Output(ctx(t), "fail"); err == nil || !strings.Contains(err.Error(), "exited 7: boom") {
		t.Fatalf("nonzero exit: %v", err)
	}
}

func TestChangedHostKeyRefused(t *testing.T) {
	host, other, client := newSigner(t), newSigner(t), newSigner(t)
	ep := startServer(t, host, client, echo)
	trust := Trust{Path: filepath.Join(t.TempDir(), "known_hosts")}
	if err := trust.Add(ep, other.PublicKey()); err != nil {
		t.Fatal(err)
	}
	if _, err := Dial(ctx(t), ep, trust, []ssh.AuthMethod{ssh.PublicKeys(client)}); !errors.Is(err, ErrHostKeyChanged) {
		t.Fatalf("got %v", err)
	}
	if err := trust.Check(ep, host.PublicKey()); !errors.Is(err, ErrHostKeyChanged) {
		t.Fatalf("check: %v", err)
	}
}

func TestWrongClientKeyFails(t *testing.T) {
	host, client := newSigner(t), newSigner(t)
	ep := startServer(t, host, client, echo)
	trust := Trust{Path: filepath.Join(t.TempDir(), "known_hosts")}
	trust.Add(ep, host.PublicKey())
	if _, err := Dial(ctx(t), ep, trust, []ssh.AuthMethod{ssh.PublicKeys(newSigner(t))}); err == nil {
		t.Fatal("expected auth failure")
	}
	if _, err := Dial(ctx(t), ep, trust, nil); err == nil {
		t.Fatal("expected error without credentials")
	}
}

func TestQuoteAndAsRoot(t *testing.T) {
	if got := Quote(`a'b`); got != `'a'\''b'` {
		t.Fatal(got)
	}
	if got := AsRoot(true, "id -u"); got != `sudo -n sh -c 'id -u'` {
		t.Fatal(got)
	}
	if got := AsRoot(false, "id -u"); got != `sh -c 'id -u'` {
		t.Fatal(got)
	}
}
