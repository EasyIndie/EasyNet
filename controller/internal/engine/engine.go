// Package engine abstracts the local client core (sing-box today, Xray later).
//
// The rest of the app only knows Profiles (a directory of server-generated
// client configs, one file per format) and this interface. An engine declares
// which format it consumes and turns it into a runnable local config; UI and
// core code never build engine-specific JSON themselves (ADR-006).
package engine

import (
	"context"
	"fmt"
	"io"
	"os"
	"path/filepath"
	"sort"
)

// Format names a client config file kept in a profile directory.
type Format string

const (
	SingBox Format = "singbox" // sing-box JSON
	Clash   Format = "clash"   // Clash/Mihomo YAML
	URIList Format = "sub"     // base64 URI list
)

// Profile is a directory of fetched client configs for one server.
type Profile struct{ Dir string }

func (p Profile) Path(f Format) string { return filepath.Join(p.Dir, string(f)) }

func (p Profile) Has(f Format) bool {
	st, err := os.Stat(p.Path(f))
	return err == nil && st.Mode().IsRegular()
}

// Options tune the runnable local config.
type Options struct {
	ListenPort int // local mixed (HTTP+SOCKS) proxy port
}

// Engine is a local client core.
type Engine interface {
	Name() string
	// Input is the profile format this engine consumes.
	Input() Format
	// Prepare converts the fetched config into a config safe to run locally.
	Prepare(src []byte, opts Options) ([]byte, error)
	// Check validates a prepared config with the real engine binary.
	Check(ctx context.Context, configPath string) error
	// Run blocks until ctx is cancelled or the engine exits.
	Run(ctx context.Context, configPath string, stdout, stderr io.Writer) error
}

var registry = map[string]func() Engine{}

func register(name string, f func() Engine) { registry[name] = f }

// Get returns the named engine.
func Get(name string) (Engine, error) {
	f, ok := registry[name]
	if !ok {
		return nil, fmt.Errorf("unknown engine %q (available: %v)", name, Names())
	}
	return f(), nil
}

// Names lists registered engines.
func Names() []string {
	var n []string
	for k := range registry {
		n = append(n, k)
	}
	sort.Strings(n)
	return n
}

// Default is the engine used when none is chosen.
const Default = "sing-box"
