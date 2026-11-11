package deploy

import (
	"archive/tar"
	"bytes"
	"compress/gzip"
	"io"
	"os"
	"os/exec"
	"path/filepath"
	"strings"
	"testing"
)

func TestParseEnvAndWithProfile(t *testing.T) {
	src := "# comment\nexport EASYNET_DOMAIN=\"vpn.example.com\"\nEASYNET_PROFILE=balanced\nOTHER=x\nEASYNET_WEB_ROOT='/srv/www'\n"
	e := ParseEnv([]byte(src))
	if e.Get("EASYNET_DOMAIN") != "vpn.example.com" || e.WebRoot() != "/srv/www" || e.Get("OTHER") != "" {
		t.Fatalf("parse: %+v", e.vals)
	}
	if got := strings.Join(e.Keys(), ","); got != "EASYNET_DOMAIN,EASYNET_PROFILE,EASYNET_WEB_ROOT" {
		t.Fatal(got)
	}
	out := string(e.WithProfile("compat"))
	if strings.Contains(out, "EASYNET_PROFILE=balanced") || !strings.HasSuffix(out, "EASYNET_PROFILE=compat\n") || !strings.Contains(out, "# comment\n") {
		t.Fatalf("rewrite:\n%s", out)
	}
	if ParseEnv(nil).WebRoot() != "/var/www/html" {
		t.Fatal("default web root")
	}
}

func TestReadEnvRequiresPrivateMode(t *testing.T) {
	p := filepath.Join(t.TempDir(), ".env")
	os.WriteFile(p, []byte("EASYNET_DOMAIN=example.com\n"), 0o644)
	if _, err := ReadEnv(p); err == nil || !strings.Contains(err.Error(), "chmod 600") {
		t.Fatalf("got %v", err)
	}
	os.Chmod(p, 0o600)
	if _, err := ReadEnv(p); err != nil {
		t.Fatal(err)
	}
}

func TestBundleContainsScriptsWithModes(t *testing.T) {
	root := t.TempDir()
	os.MkdirAll(filepath.Join(root, "scripts", "core"), 0o755)
	os.WriteFile(filepath.Join(root, "scripts", "deploy.sh"), []byte("#!/bin/bash\n"), 0o755)
	os.WriteFile(filepath.Join(root, "scripts", "core", "x.sh"), []byte("x"), 0o644)
	os.WriteFile(filepath.Join(root, ".env"), []byte("secret"), 0o600)
	os.Symlink("/etc/passwd", filepath.Join(root, "scripts", "link"))

	data, err := Bundle(root)
	if err != nil {
		t.Fatal(err)
	}
	gz, err := gzip.NewReader(bytes.NewReader(data))
	if err != nil {
		t.Fatal(err)
	}
	tr := tar.NewReader(gz)
	got := map[string]int64{}
	for {
		h, err := tr.Next()
		if err == io.EOF {
			break
		}
		if err != nil {
			t.Fatal(err)
		}
		got[h.Name] = h.Mode
		if h.Uid != 0 || h.Gid != 0 {
			t.Fatalf("%s owner %d:%d", h.Name, h.Uid, h.Gid)
		}
	}
	if got["scripts/deploy.sh"] != 0o755 || got["scripts/core/x.sh"] != 0o644 {
		t.Fatalf("modes: %v", got)
	}
	for name := range got {
		if !strings.HasPrefix(name, "scripts/") || strings.Contains(name, "link") {
			t.Fatalf("unexpected entry %s", name)
		}
	}
}

func TestFindSource(t *testing.T) {
	root := t.TempDir()
	os.MkdirAll(filepath.Join(root, "scripts"), 0o755)
	os.WriteFile(filepath.Join(root, "scripts", "deploy.sh"), nil, 0o755)
	deep := filepath.Join(root, "controller", "cmd")
	os.MkdirAll(deep, 0o755)
	got, err := FindSource(deep)
	if err != nil {
		t.Fatal(err)
	}
	if want, _ := filepath.EvalSymlinks(root); got != root && got != want {
		t.Fatalf("got %s want %s", got, root)
	}
}

func TestEvaluate(t *testing.T) {
	ok := "os=ubuntu 24.04\narch=x86_64\nroot=yes\nsystemd=yes\ndisk_free_mb=20000\nmem_mb=512\ninstalled=no\n"
	fs := Evaluate([]byte(ok))
	if Blocking(fs) {
		t.Fatalf("unexpected block: %+v", fs)
	}
	var memWarn bool
	for _, f := range fs {
		memWarn = memWarn || (f.Name == "memory" && f.Status == "warn")
	}
	if !memWarn {
		t.Fatal("expected memory warning")
	}
	if !Blocking(Evaluate([]byte("os=centos 9\narch=x86_64\nroot=yes\nsystemd=yes\ndisk_free_mb=20000\nmem_mb=2048\n"))) {
		t.Fatal("centos should block")
	}
	if !Blocking(Evaluate([]byte("os=debian 12\narch=x86_64\nroot=no\nsystemd=yes\ndisk_free_mb=20000\nmem_mb=2048\n"))) {
		t.Fatal("no root should block")
	}
}

// The remote snippets must at least be valid POSIX sh.
func TestSnippetsParse(t *testing.T) {
	for _, s := range []string{UploadScriptsCmd(), UploadEnvCmd(), RunDeployCmd(), PreflightCmd, EasynetCmd("logs", "x'y"), FetchCmd("/var/www/it's", "singbox")} {
		if out, err := exec.Command("sh", "-n", "-c", s).CombinedOutput(); err != nil {
			t.Fatalf("sh -n failed for %q: %s", s, out)
		}
	}
	if !strings.Contains(FetchCmd("/var/www/html/", "singbox"), "'/var/www/html/singbox'") {
		t.Fatal(FetchCmd("/var/www/html/", "singbox"))
	}
}

// Run the upload snippets against a temp dir (by rewriting InstallDir) to check behaviour.
func TestUploadSnippetsLocally(t *testing.T) {
	dir := t.TempDir()
	root := t.TempDir()
	os.MkdirAll(filepath.Join(root, "scripts"), 0o755)
	os.WriteFile(filepath.Join(root, "scripts", "deploy.sh"), []byte("v2"), 0o755)
	bundle, err := Bundle(root)
	if err != nil {
		t.Fatal(err)
	}
	os.MkdirAll(filepath.Join(dir, "scripts", "stale"), 0o755)
	os.WriteFile(filepath.Join(dir, ".env"), []byte("old"), 0o600)

	run := func(script string, stdin []byte) {
		t.Helper()
		cmd := exec.Command("sh", "-c", strings.ReplaceAll(script, InstallDir, dir))
		cmd.Stdin = bytes.NewReader(stdin)
		if out, err := cmd.CombinedOutput(); err != nil {
			t.Fatalf("%v: %s", err, out)
		}
	}
	run(strings.ReplaceAll(UploadScriptsCmd(), " --no-same-owner", ""), bundle)
	if b, _ := os.ReadFile(filepath.Join(dir, "scripts", "deploy.sh")); string(b) != "v2" {
		t.Fatal("scripts not replaced")
	}
	if _, err := os.Stat(filepath.Join(dir, "scripts", "stale")); !os.IsNotExist(err) {
		t.Fatal("stale files kept")
	}
	run(UploadEnvCmd(), []byte("EASYNET_PROFILE=compat\n"))
	st, _ := os.Stat(filepath.Join(dir, ".env"))
	if st.Mode().Perm() != 0o600 {
		t.Fatalf("env mode %v", st.Mode())
	}
	if b, _ := os.ReadFile(filepath.Join(dir, ".env.prev")); string(b) != "old" {
		t.Fatal("no backup")
	}
	entries, _ := os.ReadDir(dir)
	for _, e := range entries {
		if strings.HasPrefix(e.Name(), ".upload") {
			t.Fatal("upload temp dir left behind")
		}
	}
}
