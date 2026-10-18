// Package sshtransport provides one explicitly bound, read-only SSH operation.
package sshtransport

import (
	"context"
	"encoding/base64"
	"errors"
	"os"
	"path/filepath"
	"runtime"
	"strconv"
	"strings"
	"time"

	"github.com/EasyIndie/EasyNet/controller/internal/inventory"
)

type Error string

func (e Error) Error() string { return string(e) }

const (
	Invalid           Error = "invalid-request"
	Unsupported       Error = "unsupported-platform"
	NotFound          Error = "target-not-found"
	Conflict          Error = "generation-conflict"
	ReferenceMismatch Error = "credential-reference-mismatch"
	HostMismatch      Error = "hostkey-mismatch"
	UnsupportedHost   Error = "unsupported-host-key"
	Credential        Error = "credential-unavailable"
	UnsafeSocket      Error = "unsafe-agent-socket"
	AgentLimit        Error = "agent-protocol-limit"
	Connection        Error = "connection-failed"
	Deadline          Error = "deadline-exceeded"
	Cancelled         Error = "cancelled"
	Unknown           Error = "probe-outcome-unknown"
	Output            Error = "output-failed"
)

func Code(err error) string {
	var e Error
	if errors.As(err, &e) {
		return string(e)
	}
	return inventory.Code(err)
}

const FixedCommand = "LC_ALL=C /usr/bin/id -u"
const DefaultTimeout = 5 * time.Second
const MaxTimeout = 15 * time.Second

type TargetSnapshot struct {
	Target     inventory.Target
	Generation int64
	Timeout    time.Duration
}
type ProbeRequest struct {
	Target                 TargetSnapshot
	CredentialRef          string
	ExpectedHostKeySHA256  string
	ConfirmHostKey         bool
	AgentSocket            string
	AgentKeySHA256         string
	AllowAgentConfirmation bool
}
type ObservedHostKey struct {
	TargetID    string `json:"targetId"`
	Generation  int64  `json:"generation"`
	Status      string `json:"status"`
	Algorithm   string `json:"algorithm"`
	Fingerprint string `json:"fingerprint"`
}
type ProbeResult struct {
	TargetID   string `json:"targetId"`
	Generation int64  `json:"generation"`
	Status     string `json:"status"`
	UID        uint32 `json:"uid"`
}

func supported() bool {
	return runtime.GOOS == "darwin" && runtime.GOARCH == "arm64" && os.Getuid() > 0 && os.Getuid() == os.Geteuid()
}
func ValidFingerprint(s string) bool {
	if !strings.HasPrefix(s, "SHA256:") {
		return false
	}
	b, e := base64.RawStdEncoding.DecodeString(strings.TrimPrefix(s, "SHA256:"))
	return e == nil && len(b) == 32 && "SHA256:"+base64.RawStdEncoding.EncodeToString(b) == s
}
func (t TargetSnapshot) validate() error {
	if t.Target.Validate() != nil || t.Generation < 0 || t.Generation > inventory.MaxGeneration || t.Timeout < 0 || t.Timeout > MaxTimeout {
		return Invalid
	}
	return nil
}
func (r ProbeRequest) validate() error {
	if r.Target.validate() != nil || !ValidFingerprint(r.ExpectedHostKeySHA256) || !r.ConfirmHostKey || !ValidFingerprint(r.AgentKeySHA256) || !r.AllowAgentConfirmation || r.AgentSocket == "" || !filepath.IsAbs(r.AgentSocket) || filepath.Clean(r.AgentSocket) != r.AgentSocket || strings.ContainsRune(r.AgentSocket, 0) {
		return Invalid
	}
	credentialTarget := r.Target.Target
	credentialTarget.CredentialRef = r.CredentialRef
	if credentialTarget.Validate() != nil {
		return Invalid
	}
	if r.CredentialRef != r.Target.Target.CredentialRef {
		return ReferenceMismatch
	}
	return nil
}

// Bind captures a value copy and releases inventory storage before networking.
func Bind(path, id string, expected int64, timeout time.Duration) (TargetSnapshot, error) {
	if !inventory.ValidID(id) || expected < 0 || expected > inventory.MaxGeneration || timeout < 0 || timeout > MaxTimeout {
		return TargetSnapshot{}, Invalid
	}
	s, e := inventory.List(path)
	if e != nil {
		return TargetSnapshot{}, e
	}
	if s.Generation != expected {
		return TargetSnapshot{}, Conflict
	}
	for _, t := range s.Targets {
		if t.ID == id {
			return TargetSnapshot{t, s.Generation, timeout}, nil
		}
	}
	return TargetSnapshot{}, NotFound
}
func operationContext(ctx context.Context, t TargetSnapshot) (context.Context, context.CancelFunc) {
	d := t.Timeout
	if d == 0 {
		d = DefaultTimeout
	}
	return context.WithTimeout(ctx, d)
}
func contextError(ctx context.Context, fallback error) error {
	if errors.Is(ctx.Err(), context.DeadlineExceeded) {
		return Deadline
	}
	if ctx.Err() != nil {
		return Cancelled
	}
	// A socket deadline can wake a reader just before the context timer runs.
	if deadline, ok := ctx.Deadline(); ok && !time.Now().Before(deadline) {
		return Deadline
	}
	return fallback
}
func parseUID(out, stderr string) (uint32, error) {
	if stderr != "" || !strings.HasSuffix(out, "\n") {
		return 0, Unknown
	}
	s := strings.TrimSuffix(out, "\n")
	n, e := strconv.ParseUint(s, 10, 32)
	if e != nil || strconv.FormatUint(n, 10) != s {
		return 0, Unknown
	}
	return uint32(n), nil
}
