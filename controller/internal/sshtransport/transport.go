package sshtransport

import (
	"context"
	"encoding/binary"
	"errors"
	"io"
	"net"
	"os"
	"strconv"
	"sync"
	"sync/atomic"

	"golang.org/x/crypto/ssh"
)

var observedStop = errors.New("internal-observation-complete")

// owned holds exclusive connections. The watcher is always joined before return.
type owned struct {
	mu          sync.Mutex
	closed      bool
	connections []net.Conn
	stop, done  chan struct{}
}

func newOwned(ctx context.Context) *owned {
	o := &owned{stop: make(chan struct{}), done: make(chan struct{})}
	go func() {
		defer close(o.done)
		select {
		case <-ctx.Done():
			o.close()
		case <-o.stop:
		}
	}()
	return o
}
func (o *owned) add(c net.Conn) bool {
	o.mu.Lock()
	defer o.mu.Unlock()
	if o.closed {
		_ = c.Close()
		return false
	}
	o.connections = append(o.connections, c)
	return true
}
func (o *owned) close() {
	o.mu.Lock()
	defer o.mu.Unlock()
	o.closed = true
	for _, c := range o.connections {
		_ = c.Close()
	}
}
func (o *owned) finish() { o.close(); close(o.stop); <-o.done }
func dialSSH(ctx context.Context, o *owned, t TargetSnapshot) (net.Conn, error) {
	c, e := (&net.Dialer{}).DialContext(ctx, "tcp", net.JoinHostPort(t.Target.SSH.Host, strconv.Itoa(t.Target.SSH.Port)))
	if e != nil {
		return nil, contextError(ctx, Connection)
	}
	if !o.add(c) {
		return nil, contextError(ctx, Connection)
	}
	if d, ok := ctx.Deadline(); ok {
		if c.SetDeadline(d) != nil {
			return nil, Connection
		}
	}
	return c, nil
}
func Observe(ctx context.Context, target TargetSnapshot) (ObservedHostKey, error) {
	var result ObservedHostKey
	if ctx == nil {
		return result, Invalid
	}
	if target.validate() != nil {
		return result, Invalid
	}
	if !supported() {
		return result, Unsupported
	}
	ctx, cancel := operationContext(ctx, target)
	defer cancel()
	o := newOwned(ctx)
	defer o.finish()
	c, e := dialSSH(ctx, o, target)
	if e != nil {
		return result, e
	}
	observed := false
	config := &ssh.ClientConfig{User: target.Target.SSH.User, HostKeyAlgorithms: []string{ssh.KeyAlgoED25519}, HostKeyCallback: func(_ string, _ net.Addr, key ssh.PublicKey) error {
		if key.Type() != ssh.KeyAlgoED25519 {
			return UnsupportedHost
		}
		result = ObservedHostKey{target.Target.ID, target.Generation, "observed-untrusted", key.Type(), ssh.FingerprintSHA256(key)}
		observed = true
		return observedStop
	}}
	conn, _, _, e := ssh.NewClientConn(c, c.RemoteAddr().String(), config)
	if conn != nil {
		_ = conn.Close()
		_ = conn.Wait()
	}
	if observed && errors.Is(e, observedStop) && ctx.Err() == nil {
		return result, nil
	}
	var negotiation *ssh.AlgorithmNegotiationError
	if errors.As(e, &negotiation) && negotiation.What == "host key" {
		return ObservedHostKey{}, contextError(ctx, UnsupportedHost)
	}
	return ObservedHostKey{}, contextError(ctx, Connection)
}

// cappedOutput shares accounting between both output streams. Owned copy workers
// are joined explicitly before the request returns.
type cappedOutput struct {
	mu             sync.Mutex
	stdout, stderr []byte
	overflow       bool
	close          func()
}
type outputStream struct {
	output *cappedOutput
	stderr bool
}

func (w outputStream) Write(p []byte) (int, error) {
	b := w.output
	b.mu.Lock()
	if b.overflow || len(p) > 4096-len(b.stdout)-len(b.stderr) {
		b.overflow = true
		b.mu.Unlock()
		b.close()
		return 0, Unknown
	}
	if w.stderr {
		b.stderr = append(b.stderr, p...)
	} else {
		b.stdout = append(b.stdout, p...)
	}
	b.mu.Unlock()
	return len(p), nil
}
func Probe(ctx context.Context, request ProbeRequest) (ProbeResult, error) {
	var result ProbeResult
	if ctx == nil {
		return result, Invalid
	}
	if e := request.validate(); e != nil {
		return result, e
	}
	if !supported() {
		return result, Unsupported
	}
	target := request.Target
	ctx, cancel := operationContext(ctx, target)
	defer cancel()
	o := newOwned(ctx)
	defer o.finish()
	c, e := dialSSH(ctx, o, target)
	if e != nil {
		return result, e
	}
	var hostError, authError error
	matched := false
	var framed *framedAgent
	var signed atomic.Bool
	config := &ssh.ClientConfig{User: target.Target.SSH.User, HostKeyAlgorithms: []string{ssh.KeyAlgoED25519}, HostKeyCallback: func(_ string, _ net.Addr, key ssh.PublicKey) error {
		if key.Type() != ssh.KeyAlgoED25519 {
			hostError = UnsupportedHost
			return hostError
		}
		if ssh.FingerprintSHA256(key) != request.ExpectedHostKeySHA256 {
			hostError = HostMismatch
			return hostError
		}
		matched = true
		return nil
	}}
	config.Auth = []ssh.AuthMethod{ssh.PublicKeysCallback(func() ([]ssh.Signer, error) {
		if !matched {
			authError = HostMismatch
			return nil, authError
		}
		before, parent, e := socketInfo(request.AgentSocket)
		if e != nil {
			authError = e
			return nil, e
		}
		ac, e := (&net.Dialer{}).DialContext(ctx, "unix", request.AgentSocket)
		if e != nil {
			authError = Credential
			return nil, authError
		}
		if !o.add(ac) {
			authError = Credential
			return nil, authError
		}
		if d, ok := ctx.Deadline(); ok {
			if ac.SetDeadline(d) != nil {
				authError = Credential
				return nil, authError
			}
		}
		after, parentAfter, e := socketInfo(request.AgentSocket)
		if e != nil || !os.SameFile(before, after) || !os.SameFile(parent, parentAfter) {
			authError = UnsafeSocket
			return nil, authError
		}
		framed = &framedAgent{Conn: ac}
		signer, e := chooseSigner(framed, request.AgentKeySHA256, &signed)
		if e != nil {
			authError = e
			return nil, e
		}
		return []ssh.Signer{signer}, nil
	})}
	conn, chans, reqs, e := ssh.NewClientConn(c, c.RemoteAddr().String(), config)
	if e != nil {
		var negotiation *ssh.AlgorithmNegotiationError
		if errors.As(e, &negotiation) && negotiation.What == "host key" {
			return result, contextError(ctx, UnsupportedHost)
		}
		if hostError != nil {
			return result, contextError(ctx, hostError)
		}
		if framed != nil && framed.limited() {
			return result, contextError(ctx, AgentLimit)
		}
		if authError != nil {
			return result, contextError(ctx, authError)
		}
		if matched {
			return result, contextError(ctx, Credential)
		}
		return result, contextError(ctx, Connection)
	}
	var connectionWorkers sync.WaitGroup
	defer func() {
		o.close()
		_ = conn.Close()
		_ = conn.Wait()
		connectionWorkers.Wait()
	}()
	connectionWorkers.Add(2)
	go func() {
		defer connectionWorkers.Done()
		for request := range reqs {
			_ = request.Reply(false, nil)
		}
	}()
	go func() {
		defer connectionWorkers.Done()
		for incoming := range chans {
			_ = incoming.Reject(ssh.Prohibited, "unsupported")
		}
	}()
	// Keep the mux drains running even while refusing a peer that accepted
	// "none" or an unsigned public-key query without the selected signature.
	if !signed.Load() {
		return result, Credential
	}
	channel, requests, e := conn.OpenChannel("session", nil)
	if e != nil {
		return result, contextError(ctx, Connection)
	}
	defer channel.Close()
	output := &cappedOutput{close: o.close}
	var sessionWorkers sync.WaitGroup
	var streamErrors [2]error
	exitCount := 0
	validExit := true
	sessionWorkers.Add(3)
	go func() {
		defer sessionWorkers.Done()
		_, streamErrors[0] = io.Copy(outputStream{output, false}, channel)
	}()
	go func() {
		defer sessionWorkers.Done()
		_, streamErrors[1] = io.Copy(outputStream{output, true}, channel.Stderr())
	}()
	go func() {
		defer sessionWorkers.Done()
		for request := range requests {
			if request.Type != "exit-status" || len(request.Payload) != 4 {
				validExit = false
			} else {
				exitCount++
				if binary.BigEndian.Uint32(request.Payload) != 0 {
					validExit = false
				}
			}
			if request.WantReply {
				_ = request.Reply(false, nil)
			}
		}
	}()
	defer func() { o.close(); sessionWorkers.Wait() }()
	if ctx.Err() != nil {
		return result, contextError(ctx, Connection)
	}
	// From this send onward a lost acknowledgment cannot establish non-dispatch.
	accepted, e := channel.SendRequest("exec", true, ssh.Marshal(struct{ Command string }{FixedCommand}))
	if e != nil || !accepted {
		return result, Unknown
	}
	sessionWorkers.Wait()
	if ctx.Err() != nil || streamErrors[0] != nil || streamErrors[1] != nil || !validExit || exitCount != 1 {
		return result, Unknown
	}
	output.mu.Lock()
	defer output.mu.Unlock()
	if output.overflow {
		return result, Unknown
	}
	uid, e := parseUID(string(output.stdout), string(output.stderr))
	if e != nil {
		return result, Unknown
	}
	return ProbeResult{target.Target.ID, target.Generation, "success", uid}, nil
}
