package engine

import (
	"context"
	"encoding/json"
	"os"
	"path/filepath"
	"strings"
	"testing"
)

// Shape produced by scripts/generate_subscription.sh generate_singbox_config.
const serverConfig = `{
  "log": {"level": "info", "timestamp": true},
  "inbounds": [{"type": "mixed", "tag": "mixed-in", "listen": "0.0.0.0", "listen_port": 7890}],
  "outbounds": [{"type": "selector", "tag": "Proxy", "outbounds": ["DIRECT"]}, {"type": "direct", "tag": "DIRECT"}],
  "route": {"final": "Proxy", "rule_set": [{"tag": "big", "update_interval": 86400000000000}]}
}`

func TestSingBoxPrepareBindsLoopback(t *testing.T) {
	e, err := Get("sing-box")
	if err != nil {
		t.Fatal(err)
	}
	if e.Input() != SingBox {
		t.Fatal(e.Input())
	}
	out, err := e.Prepare([]byte(serverConfig), Options{ListenPort: 10808})
	if err != nil {
		t.Fatal(err)
	}
	var cfg struct {
		Inbounds []map[string]any `json:"inbounds"`
		Route    map[string]any   `json:"route"`
	}
	if err := json.Unmarshal(out, &cfg); err != nil {
		t.Fatal(err)
	}
	in := cfg.Inbounds[0]
	if in["listen"] != "127.0.0.1" || in["listen_port"] != float64(10808) {
		t.Fatalf("inbound %v", in)
	}
	if cfg.Route["final"] != "Proxy" {
		t.Fatal("route lost")
	}
	// Large integers must survive unchanged (no float rounding).
	if !strings.Contains(string(out), "86400000000000") {
		t.Fatal("number precision lost")
	}
}

func TestSingBoxPrepareRejects(t *testing.T) {
	e, _ := Get("sing-box")
	if _, err := e.Prepare([]byte(`{"inbounds":[{"type":"tun"}]}`), Options{}); err == nil {
		t.Fatal("expected error without proxy inbound")
	}
	if _, err := e.Prepare([]byte(`not json`), Options{}); err == nil {
		t.Fatal("expected parse error")
	}
	if _, err := Get("xray"); err == nil {
		t.Fatal("unknown engine should fail")
	}
}

// Realistic config validated with the real sing-box binary when available
// (set EASYNET_SINGBOX or put sing-box on PATH).
const realisticConfig = `{
  "log": {"level": "info"},
  "inbounds": [{"type": "mixed", "tag": "mixed-in", "listen": "0.0.0.0", "listen_port": 7890}],
  "outbounds": [
    {"type": "selector", "tag": "Proxy", "outbounds": ["hy2", "reality", "DIRECT"]},
    {"type": "hysteria2", "tag": "hy2", "server": "vpn.example.com", "server_port": 443, "password": "x",
     "tls": {"enabled": true, "server_name": "vpn.example.com"}},
    {"type": "vless", "tag": "reality", "server": "203.0.113.7", "server_port": 8443,
     "uuid": "b831381d-6324-4d53-ad4f-8cda48b30811", "flow": "xtls-rprx-vision",
     "tls": {"enabled": true, "server_name": "vpn.example.com", "utls": {"enabled": true, "fingerprint": "chrome"},
             "reality": {"enabled": true, "public_key": "jNXHt1yRo0vDuchQlIP6Z0ZvjT3KtzVI-T4E7RoLJS0", "short_id": "0123abcd"}}},
    {"type": "direct", "tag": "DIRECT"}
  ],
  "route": {"final": "Proxy"}
}`

func TestSingBoxCheckRealBinary(t *testing.T) {
	e, _ := Get("sing-box")
	if _, err := e.(*singBox).binary(); err != nil {
		t.Skip("sing-box binary not available")
	}
	out, err := e.Prepare([]byte(realisticConfig), Options{ListenPort: 17890})
	if err != nil {
		t.Fatal(err)
	}
	path := filepath.Join(t.TempDir(), "run.json")
	if err := os.WriteFile(path, out, 0o600); err != nil {
		t.Fatal(err)
	}
	if err := e.Check(context.Background(), path); err != nil {
		t.Fatal(err)
	}
	os.WriteFile(path, []byte(`{"outbounds":[{"type":"nope"}]}`), 0o600)
	if err := e.Check(context.Background(), path); err == nil {
		t.Fatal("invalid config passed check")
	}
}
