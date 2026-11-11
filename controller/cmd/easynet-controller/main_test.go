package main

import (
	"bytes"
	"context"
	"os"
	"path/filepath"
	"runtime"
	"strings"
	"testing"
)

// stateRoot returns a private state dir; the inventory requires private ancestors.
func stateRoot(t *testing.T) string {
	t.Helper()
	if runtime.GOOS != "darwin" || runtime.GOARCH != "arm64" {
		t.Skip("local inventory is qualified on macOS arm64 only")
	}
	base, err := os.MkdirTemp("/private/tmp", "easynet-cli-")
	if err != nil {
		t.Fatal(err)
	}
	t.Cleanup(func() { os.RemoveAll(base) })
	return filepath.Join(base, "state")
}

func cli(t *testing.T, root, stdin string, args ...string) (int, string, string) {
	t.Helper()
	var out, errOut bytes.Buffer
	full := append([]string{"--state-dir", root}, args...)
	code := run(context.Background(), full, strings.NewReader(stdin), &out, &errOut)
	return code, out.String(), errOut.String()
}

func TestVersionAndHelp(t *testing.T) {
	var out bytes.Buffer
	if run(context.Background(), []string{"--version"}, nil, &out, &out) != 0 || !strings.Contains(out.String(), version) {
		t.Fatal(out.String())
	}
	out.Reset()
	if run(context.Background(), []string{"help"}, nil, &out, &out) != 0 || !strings.Contains(out.String(), "server add") {
		t.Fatal(out.String())
	}
}

func TestServerLifecycle(t *testing.T) {
	root := stateRoot(t)
	if code, out, _ := cli(t, root, "", "server", "list"); code != 0 || !strings.Contains(out, "no servers yet") {
		t.Fatalf("%d %s", code, out)
	}
	if st, err := os.Stat(root); err != nil || st.Mode().Perm() != 0o700 {
		t.Fatalf("state root: %v %v", st, err)
	}
	if code, out, e := cli(t, root, "", "server", "add", "tokyo", "--host", "vps.example.com"); code != 0 || !strings.Contains(out, "server trust tokyo") {
		t.Fatalf("%d %s %s", code, out, e)
	}
	if code, _, e := cli(t, root, "", "server", "add", "osaka", "--host", "203.0.113.7", "--port", "2222", "--user", "ubuntu"); code != 0 {
		t.Fatal(e)
	}
	code, out, _ := cli(t, root, "", "server", "list")
	if code != 0 || !strings.Contains(out, "tokyo") || !strings.Contains(out, "2222") || !strings.Contains(out, "ubuntu") {
		t.Fatalf("list: %s", out)
	}
	if code, _, e := cli(t, root, "", "server", "add", "tokyo", "--host", "other.example.com"); code == 0 {
		t.Fatal("duplicate add should fail")
	} else if e == "" {
		t.Fatal("no error text")
	}
	if code, out, _ := cli(t, root, "", "server", "remove", "tokyo"); code != 0 || !strings.Contains(out, "untouched") {
		t.Fatal(out)
	}
	if _, out, _ := cli(t, root, "", "server", "list"); strings.Contains(out, "tokyo") {
		t.Fatal("not removed")
	}
	if code, _, e := cli(t, root, "", "server", "remove", "tokyo"); code != 1 || !strings.Contains(e, "no server named") {
		t.Fatalf("%d %s", code, e)
	}
}

func TestRejectsBadInput(t *testing.T) {
	root := stateRoot(t)
	cases := [][]string{
		{"server", "add", "1bad", "--host", "example.com"},
		{"server", "add", "ok"},
		{"server", "add", "ok", "--host", "not a host"},
		{"deploy", "x", "--env", "/tmp/e"},                      // missing profile
		{"deploy", "x", "--env", "/tmp/e", "--profile", "prod"}, // invalid profile
		{"restart", "x"},
		{"bogus"},
	}
	for _, c := range cases {
		if code, _, _ := cli(t, root, "", c...); code == 0 {
			t.Errorf("%v: expected failure", c)
		}
	}
	cli(t, root, "", "server", "add", "a", "--host", "example.com")
	if code, _, e := cli(t, root, "", "logs", "a", "x;rm -rf /"); code == 0 || !strings.Contains(e, "invalid service") {
		t.Fatalf("%d %s", code, e)
	}
	if code, _, e := cli(t, root, "", "connect", "a"); code == 0 || !strings.Contains(e, "profile fetch a") {
		t.Fatalf("%d %s", code, e)
	}
}
