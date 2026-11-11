package engine

import (
	"bytes"
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"os"
	"os/exec"
	"strings"
	"syscall"
	"time"
)

func init() { register("sing-box", func() Engine { return &singBox{} }) }

// singBox runs the sing-box binary found on PATH (or $EASYNET_SINGBOX).
type singBox struct{}

func (*singBox) Name() string  { return "sing-box" }
func (*singBox) Input() Format { return SingBox }

func (*singBox) binary() (string, error) {
	if p := os.Getenv("EASYNET_SINGBOX"); p != "" {
		return p, nil
	}
	p, err := exec.LookPath("sing-box")
	if err != nil {
		return "", errors.New("sing-box not found on PATH (install it, e.g. `brew install sing-box`, or set EASYNET_SINGBOX)")
	}
	return p, nil
}

// Prepare rebinds proxy inbounds to loopback. The server-generated config is
// meant for headless gateways and listens on 0.0.0.0, which would expose an
// open proxy to the local network.
func (*singBox) Prepare(src []byte, opts Options) ([]byte, error) {
	var cfg map[string]any
	dec := json.NewDecoder(bytes.NewReader(src))
	dec.UseNumber()
	if err := dec.Decode(&cfg); err != nil {
		return nil, fmt.Errorf("invalid sing-box config: %w", err)
	}
	inbounds, _ := cfg["inbounds"].([]any)
	proxies := 0
	for _, raw := range inbounds {
		in, ok := raw.(map[string]any)
		if !ok {
			continue
		}
		switch in["type"] {
		case "mixed", "socks", "http":
			in["listen"] = "127.0.0.1"
			if opts.ListenPort > 0 {
				in["listen_port"] = opts.ListenPort
			}
			proxies++
		}
	}
	if proxies == 0 {
		return nil, errors.New("sing-box config has no mixed/socks/http inbound")
	}
	return json.MarshalIndent(cfg, "", "  ")
}

func (s *singBox) Check(ctx context.Context, path string) error {
	bin, err := s.binary()
	if err != nil {
		return err
	}
	out, err := exec.CommandContext(ctx, bin, "check", "-c", path).CombinedOutput()
	if err != nil {
		return fmt.Errorf("sing-box check failed: %s", strings.TrimSpace(string(out)))
	}
	return nil
}

func (s *singBox) Run(ctx context.Context, path string, stdout, stderr io.Writer) error {
	bin, err := s.binary()
	if err != nil {
		return err
	}
	cmd := exec.CommandContext(ctx, bin, "run", "-c", path)
	cmd.Stdout, cmd.Stderr = stdout, stderr
	cmd.Cancel = func() error { return cmd.Process.Signal(syscall.SIGINT) }
	cmd.WaitDelay = 5 * time.Second
	err = cmd.Run()
	if ctx.Err() != nil {
		return nil // stopped by the user
	}
	return err
}
