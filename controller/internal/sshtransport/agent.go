package sshtransport

import (
	"bytes"
	"encoding/binary"
	"io"
	"net"
	"os"
	"path/filepath"
	"sync"
	"sync/atomic"

	"github.com/EasyIndie/EasyNet/controller/internal/privatepath"
	"golang.org/x/crypto/ssh"
	"golang.org/x/crypto/ssh/agent"
)

// framedAgent validates a complete bounded frame before upstream sees its header.
// ssh/agent serializes request/response pairs; each direction has its own counter.
type framedAgent struct {
	net.Conn
	readMu, writeMu       sync.Mutex
	pending               *bytes.Reader
	readTotal, writeTotal int
	failed                bool
	mu                    sync.Mutex
}

func (f *framedAgent) limit() error {
	f.mu.Lock()
	f.failed = true
	f.mu.Unlock()
	_ = f.Conn.Close()
	return AgentLimit
}
func (f *framedAgent) limited() bool { f.mu.Lock(); defer f.mu.Unlock(); return f.failed }
func (f *framedAgent) Read(p []byte) (int, error) {
	f.readMu.Lock()
	defer f.readMu.Unlock()
	if len(p) == 0 {
		return 0, nil
	}
	if f.pending == nil || f.pending.Len() == 0 {
		var h [4]byte
		if _, e := io.ReadFull(f.Conn, h[:]); e != nil {
			return 0, e
		}
		n := binary.BigEndian.Uint32(h[:])
		if n == 0 || n > 8188 || f.readTotal+4+int(n) > 16384 {
			return 0, f.limit()
		}
		b := make([]byte, int(n)+4)
		copy(b, h[:])
		if _, e := io.ReadFull(f.Conn, b[4:]); e != nil {
			return 0, e
		}
		if b[4] == 12 {
			if n < 5 {
				return 0, f.limit()
			}
			count := binary.BigEndian.Uint32(b[5:9])
			if count > 32 || uint64(count) > uint64(n-5)/8 {
				return 0, f.limit()
			}
		}
		f.readTotal += len(b)
		f.pending = bytes.NewReader(b)
	}
	return f.pending.Read(p)
}
func (f *framedAgent) Write(p []byte) (int, error) {
	f.writeMu.Lock()
	defer f.writeMu.Unlock()
	if len(p) > 8192-f.writeTotal {
		return 0, f.limit()
	}
	f.writeTotal += len(p)
	return f.Conn.Write(p)
}
func socketInfo(path string) (os.FileInfo, os.FileInfo, error) {
	parent := filepath.Dir(path)
	if privatepath.CheckPath(path) != nil || privatepath.CheckObject(parent, false, privatepath.Directory) != nil || privatepath.CheckObject(path, false, privatepath.Socket) != nil {
		return nil, nil, UnsafeSocket
	}
	s, e := os.Lstat(path)
	if e != nil {
		return nil, nil, UnsafeSocket
	}
	p, e := os.Lstat(parent)
	if e != nil {
		return nil, nil, UnsafeSocket
	}
	return s, p, nil
}

type selectedSigner struct {
	key    ssh.PublicKey
	client agent.Agent
	signed *atomic.Bool
}

func (s selectedSigner) PublicKey() ssh.PublicKey { return s.key }
func (s selectedSigner) Sign(_ io.Reader, data []byte) (*ssh.Signature, error) {
	signature, err := s.client.Sign(s.key, data)
	if err != nil || signature == nil || signature.Format != ssh.KeyAlgoED25519 || s.key.Verify(data, signature) != nil {
		return nil, Credential
	}
	s.signed.Store(true)
	return signature, nil
}
func chooseSigner(f *framedAgent, fingerprint string, signed *atomic.Bool) (ssh.Signer, error) {
	a := agent.NewClient(f)
	keys, e := a.List()
	if e != nil {
		if f.limited() {
			return nil, AgentLimit
		}
		return nil, Credential
	}
	var selected ssh.PublicKey
	for _, k := range keys {
		key, e := ssh.ParsePublicKey(k.Blob)
		if e != nil {
			return nil, Credential
		}
		if ssh.FingerprintSHA256(key) == fingerprint {
			if selected != nil || key.Type() != ssh.KeyAlgoED25519 {
				return nil, Credential
			}
			selected = key
		}
	}
	if selected == nil {
		return nil, Credential
	}
	return selectedSigner{selected, a, signed}, nil
}
