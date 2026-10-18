package sshtransport

import (
	"bytes"
	"crypto/rand"
	"encoding/binary"
	"io"
	"net"
	"strconv"
	"sync/atomic"
	"testing"

	"golang.org/x/crypto/ssh"
	"golang.org/x/crypto/ssh/agent"
)

// net.Pipe is owned memory I/O, never an environment agent.
func frame(payload []byte) []byte {
	b := make([]byte, 4+len(payload))
	binary.BigEndian.PutUint32(b, uint32(len(payload)))
	copy(b[4:], payload)
	return b
}
func TestAgentFramesBoundedBeforeUpstream(t *testing.T) {
	for _, tc := range []struct {
		name string
		wire []byte
	}{
		{"huge-header", []byte{255, 255, 255, 255}}, {"zero", []byte{0, 0, 0, 0}},
		{"huge-count", frame([]byte{12, 255, 255, 255, 255})}, {"count-over-frame", frame([]byte{12, 0, 0, 0, 1})},
		{"count-over-32", frame(append([]byte{12, 0, 0, 0, 33}, make([]byte, 264)...))}, {"short-count", frame([]byte{12})},
	} {
		t.Run(tc.name, func(t *testing.T) {
			a, b := net.Pipe()
			defer a.Close()
			done := make(chan struct{})
			go func() { defer close(done); defer b.Close(); _, _ = b.Write(tc.wire) }()
			f := &framedAgent{Conn: a}
			buf := make([]byte, 4)
			if _, e := f.Read(buf); e != AgentLimit || !f.limited() {
				t.Fatal(e)
			}
			<-done
		})
	}
}
func TestAgentCumulativeAndWriteLimits(t *testing.T) {
	a, b := net.Pipe()
	defer a.Close()
	done := make(chan struct{})
	go func() {
		defer close(done)
		defer b.Close()
		for i := 0; i < 3; i++ {
			if _, e := b.Write(frame(bytes.Repeat([]byte{5}, 6000))); e != nil {
				return
			}
		}
	}()
	f := &framedAgent{Conn: a}
	for i := 0; i < 2; i++ {
		if _, e := io.CopyN(io.Discard, f, 6004); e != nil {
			t.Fatal(e)
		}
	}
	if _, e := f.Read(make([]byte, 4)); e != AgentLimit {
		t.Fatal(e)
	}
	<-done
	a, b = net.Pipe()
	defer b.Close()
	f = &framedAgent{Conn: a}
	if _, e := f.Write(make([]byte, 8193)); e != AgentLimit {
		t.Fatal(e)
	}
	a, b = net.Pipe()
	defer b.Close()
	f = &framedAgent{Conn: a}
	written := make(chan struct{})
	go func() { defer close(written); _, _ = io.CopyN(io.Discard, b, 8192) }()
	if n, e := f.Write(make([]byte, 8192)); e != nil || n != 8192 {
		t.Fatal(n, e)
	}
	if _, e := f.Write([]byte{1}); e != AgentLimit {
		t.Fatal(e)
	}
	<-written
}
func TestTruncatedAgentFrame(t *testing.T) {
	a, b := net.Pipe()
	defer a.Close()
	done := make(chan struct{})
	go func() { defer close(done); _, _ = b.Write([]byte{0, 0, 0, 4, 5}); _ = b.Close() }()
	f := &framedAgent{Conn: a}
	if _, e := f.Read(make([]byte, 4)); e == nil {
		t.Fatal("truncated frame accepted")
	}
	<-done
}

func TestAgentFrameLimitIncludesHeader(t *testing.T) {
	for _, size := range []int{8188, 8189} {
		t.Run(strconv.Itoa(size), func(t *testing.T) {
			a, b := net.Pipe()
			defer a.Close()
			done := make(chan struct{})
			go func() { defer close(done); defer b.Close(); _, _ = b.Write(frame(bytes.Repeat([]byte{5}, size))) }()
			f := &framedAgent{Conn: a}
			wire, e := io.ReadAll(f)
			if size == 8188 {
				if e != nil || len(wire) != 8192 {
					t.Fatal(len(wire), e)
				}
			} else if e != AgentLimit || len(wire) != 0 {
				t.Fatal("oversize exposed", len(wire), e)
			}
			<-done
		})
	}
}

type signatureAgent struct {
	agent.Agent
	signature *ssh.Signature
}

func (a signatureAgent) Sign(ssh.PublicKey, []byte) (*ssh.Signature, error) { return a.signature, nil }
func TestSelectedSignerRequiresVerifiableEd25519Signature(t *testing.T) {
	_, key := memoryKey(t)
	_, wrong := memoryKey(t)
	data := []byte("owned fixture authentication transcript")
	good, e := key.Sign(rand.Reader, data)
	if e != nil {
		t.Fatal(e)
	}
	wrongSig, e := wrong.Sign(rand.Reader, data)
	if e != nil {
		t.Fatal(e)
	}
	for _, sig := range []*ssh.Signature{nil, wrongSig, {Format: ssh.KeyAlgoRSA, Blob: good.Blob}, {Format: ssh.KeyAlgoED25519, Blob: []byte("invalid")}} {
		var signed atomic.Bool
		s := selectedSigner{key: key.PublicKey(), client: signatureAgent{signature: sig}, signed: &signed}
		if _, e := s.Sign(rand.Reader, data); e != Credential || signed.Load() {
			t.Fatal("accepted unverified signature", e)
		}
	}
	var signed atomic.Bool
	s := selectedSigner{key: key.PublicKey(), client: signatureAgent{signature: good}, signed: &signed}
	if _, e := s.Sign(rand.Reader, data); e != nil || !signed.Load() {
		t.Fatal(e)
	}
}
