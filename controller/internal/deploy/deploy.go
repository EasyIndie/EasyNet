// Package deploy drives the existing Bash deployment tool on a remote server:
// read-only preflight, upload of scripts/ and .env, running deploy.sh, and
// fetching the client configs it generates.
package deploy

import (
	"archive/tar"
	"bufio"
	"bytes"
	"compress/gzip"
	"errors"
	"fmt"
	"io"
	"io/fs"
	"os"
	"os/exec"
	"path/filepath"
	"regexp"
	"sort"
	"strconv"
	"strings"
)

// InstallDir is where scripts/ and .env live on the server (same as install.sh).
const InstallDir = "/opt/easynet"

const defaultWebRoot = "/var/www/html"

// Profiles accepted by deploy.sh (scripts/core/profiles.sh).
var Profiles = []string{"strict", "balanced", "compat"}

func ValidProfile(p string) bool {
	for _, x := range Profiles {
		if p == x {
			return true
		}
	}
	return false
}

// FindSource locates the repository root (the directory holding scripts/deploy.sh),
// starting at start and walking up.
func FindSource(start string) (string, error) {
	dir, err := filepath.Abs(start)
	if err != nil {
		return "", err
	}
	for {
		if st, err := os.Stat(filepath.Join(dir, "scripts", "deploy.sh")); err == nil && st.Mode().IsRegular() {
			return dir, nil
		}
		parent := filepath.Dir(dir)
		if parent == dir {
			return "", errors.New("EasyNet source (scripts/deploy.sh) not found; pass --source")
		}
		dir = parent
	}
}

// Revision describes the source checkout, e.g. "5ffd47c" or "5ffd47c-dirty".
func Revision(root string) string {
	out, err := exec.Command("git", "-C", root, "rev-parse", "--short", "HEAD").Output()
	if err != nil {
		return "unknown"
	}
	rev := strings.TrimSpace(string(out))
	if st, err := exec.Command("git", "-C", root, "status", "--porcelain", "--", "scripts").Output(); err == nil && len(bytes.TrimSpace(st)) > 0 {
		rev += "-dirty"
	}
	return rev
}

// Bundle returns a gzipped tar of root/scripts with paths "scripts/...".
func Bundle(root string) ([]byte, error) {
	var buf bytes.Buffer
	gz := gzip.NewWriter(&buf)
	tw := tar.NewWriter(gz)
	base := filepath.Join(root, "scripts")
	err := filepath.WalkDir(base, func(path string, d fs.DirEntry, err error) error {
		if err != nil {
			return err
		}
		rel, err := filepath.Rel(root, path)
		if err != nil {
			return err
		}
		info, err := d.Info()
		if err != nil {
			return err
		}
		if !info.Mode().IsRegular() && !info.IsDir() {
			return nil // skip symlinks, sockets, etc.
		}
		hdr, err := tar.FileInfoHeader(info, "")
		if err != nil {
			return err
		}
		hdr.Name = filepath.ToSlash(rel)
		if info.IsDir() {
			hdr.Name += "/"
		}
		hdr.Uid, hdr.Gid, hdr.Uname, hdr.Gname = 0, 0, "root", "root"
		hdr.Mode &= 0o755
		if err := tw.WriteHeader(hdr); err != nil {
			return err
		}
		if info.IsDir() {
			return nil
		}
		f, err := os.Open(path)
		if err != nil {
			return err
		}
		defer f.Close()
		_, err = io.Copy(tw, f)
		return err
	})
	if err != nil {
		return nil, err
	}
	if err := tw.Close(); err != nil {
		return nil, err
	}
	if err := gz.Close(); err != nil {
		return nil, err
	}
	return buf.Bytes(), nil
}

// Env is a parsed EasyNet .env file.
type Env struct {
	lines []string
	vals  map[string]string
}

var envKey = regexp.MustCompile(`^EASYNET_[A-Z0-9_]+$`)

// ReadEnv loads an .env file. It must not be readable by group/others.
func ReadEnv(path string) (Env, error) {
	st, err := os.Stat(path)
	if err != nil {
		return Env{}, err
	}
	if st.Mode().Perm()&0o077 != 0 {
		return Env{}, fmt.Errorf("%s is accessible by group/others; run: chmod 600 %s", path, path)
	}
	data, err := os.ReadFile(path)
	if err != nil {
		return Env{}, err
	}
	return ParseEnv(data), nil
}

// ParseEnv follows scripts/core/env_file.sh: KEY=VALUE, optional export, quotes.
func ParseEnv(data []byte) Env {
	e := Env{vals: map[string]string{}}
	sc := bufio.NewScanner(bytes.NewReader(data))
	for sc.Scan() {
		raw := sc.Text()
		e.lines = append(e.lines, raw)
		line := strings.TrimSpace(raw)
		if line == "" || strings.HasPrefix(line, "#") {
			continue
		}
		line = strings.TrimPrefix(line, "export ")
		k, v, ok := strings.Cut(line, "=")
		if !ok {
			continue
		}
		k, v = strings.TrimSpace(k), strings.TrimSpace(v)
		if len(v) >= 2 && (v[0] == '"' && v[len(v)-1] == '"' || v[0] == '\'' && v[len(v)-1] == '\'') {
			v = v[1 : len(v)-1]
		}
		if envKey.MatchString(k) {
			e.vals[k] = v
		}
	}
	return e
}

func (e Env) Get(k string) string { return e.vals[k] }

// Keys returns the sorted EASYNET_* keys (never values) for display.
func (e Env) Keys() []string {
	keys := make([]string, 0, len(e.vals))
	for k := range e.vals {
		keys = append(keys, k)
	}
	sort.Strings(keys)
	return keys
}

// WithProfile renders the file with EASYNET_PROFILE forced to profile.
// deploy.sh lets .env override the environment, so the profile must live here.
func (e Env) WithProfile(profile string) []byte {
	var b bytes.Buffer
	for _, raw := range e.lines {
		line := strings.TrimPrefix(strings.TrimSpace(raw), "export ")
		if k, _, ok := strings.Cut(line, "="); ok && strings.TrimSpace(k) == "EASYNET_PROFILE" {
			continue
		}
		b.WriteString(raw)
		b.WriteByte('\n')
	}
	b.WriteString("EASYNET_PROFILE=" + profile + "\n")
	return b.Bytes()
}

// WebRoot is where generate_subscription.sh writes sub/clash/singbox.
func (e Env) WebRoot() string {
	if v := e.Get("EASYNET_WEB_ROOT"); v != "" {
		return v
	}
	return defaultWebRoot
}

// Remote shell snippets. They run as root (see remote.AsRoot).

// UploadScriptsCmd replaces InstallDir/scripts with the tarball read from stdin.
func UploadScriptsCmd() string {
	return `set -eu
d=` + InstallDir + `
mkdir -p "$d"
t=$(mktemp -d "$d/.upload.XXXXXX")
trap 'rm -rf "$t"' EXIT
tar -xzf - -C "$t" --no-same-owner
test -f "$t/scripts/deploy.sh"
rm -rf "$d/scripts.prev"
if [ -d "$d/scripts" ]; then mv "$d/scripts" "$d/scripts.prev"; fi
mv "$t/scripts" "$d/scripts"
rm -rf "$d/scripts.prev"`
}

// UploadEnvCmd writes stdin to InstallDir/.env (mode 600), keeping .env.prev.
func UploadEnvCmd() string {
	return `set -eu
umask 077
d=` + InstallDir + `
mkdir -p "$d"
cat > "$d/.env.upload"
chmod 600 "$d/.env.upload"
if [ -f "$d/.env" ]; then cp -p "$d/.env" "$d/.env.prev"; fi
mv "$d/.env.upload" "$d/.env"`
}

// RunDeployCmd runs the non-interactive deployment through the server-side
// `easynet deploy` wrapper, which sets DEBIAN_FRONTEND=noninteractive and keeps
// a log readable later with `easynet logs deploy`.
func RunDeployCmd() string {
	return `cd ` + InstallDir + ` && bash scripts/easynet deploy </dev/null`
}

// EasynetCmd runs the server-side ops CLI with fixed, validated arguments.
func EasynetCmd(args ...string) string {
	q := make([]string, len(args))
	for i, a := range args {
		q[i] = "'" + strings.ReplaceAll(a, "'", `'\''`) + "'"
	}
	return `cd ` + InstallDir + ` && bash scripts/easynet ` + strings.Join(q, " ")
}

// ClientFormats are the files generate_subscription.sh publishes in the web root.
var ClientFormats = []string{"singbox", "clash", "sub"}

// FetchCmd prints the named generated file, or exits 3 if it is absent.
func FetchCmd(webRoot, name string) string {
	p := "'" + strings.ReplaceAll(strings.TrimRight(webRoot, "/")+"/"+name, "'", `'\''`) + "'"
	return `if [ -f ` + p + ` ]; then cat ` + p + `; else exit 3; fi`
}

// PreflightCmd collects read-only facts as key=value lines.
const PreflightCmd = `os=$( (. /etc/os-release 2>/dev/null && echo "$ID $VERSION_ID") || echo unknown)
echo "os=$os"
echo "arch=$(uname -m)"
if [ "$(id -u)" = 0 ] || sudo -n true 2>/dev/null; then echo root=yes; else echo root=no; fi
if command -v systemctl >/dev/null 2>&1; then echo systemd=yes; else echo systemd=no; fi
echo "disk_free_mb=$(df -Pm / 2>/dev/null | awk 'NR==2{print $4}')"
echo "mem_mb=$(awk '/MemTotal/{print int($2/1024)}' /proc/meminfo 2>/dev/null)"
if [ -f ` + InstallDir + `/scripts/deploy.sh ]; then echo installed=yes; else echo installed=no; fi`

// Finding is one preflight result.
type Finding struct {
	Name, Status, Detail string // Status: pass | warn | fail
}

// Evaluate turns PreflightCmd output into findings.
func Evaluate(out []byte) []Finding {
	f := map[string]string{}
	for _, line := range strings.Split(string(out), "\n") {
		if k, v, ok := strings.Cut(strings.TrimSpace(line), "="); ok {
			f[k] = v
		}
	}
	var r []Finding
	add := func(name string, ok bool, warnOnly bool, detail string) {
		s := "pass"
		if !ok {
			s = "fail"
			if warnOnly {
				s = "warn"
			}
		}
		r = append(r, Finding{name, s, detail})
	}
	osName := f["os"]
	add("os", strings.HasPrefix(osName, "ubuntu ") || strings.HasPrefix(osName, "debian "), false, osName+" (need Ubuntu 22.04+/Debian 11+)")
	add("arch", f["arch"] == "x86_64" || f["arch"] == "aarch64", false, f["arch"])
	add("root", f["root"] == "yes", false, "root login or passwordless sudo")
	add("systemd", f["systemd"] == "yes", false, "systemctl available")
	disk, _ := strconv.Atoi(f["disk_free_mb"])
	add("disk", disk >= 1024, false, f["disk_free_mb"]+" MB free on / (need 1024)")
	mem, _ := strconv.Atoi(f["mem_mb"])
	add("memory", mem >= 900, true, f["mem_mb"]+" MB (1 GB recommended)")
	r = append(r, Finding{"installed", "pass", "existing EasyNet install: " + f["installed"]})
	return r
}

// Blocking reports whether any finding fails.
func Blocking(fs []Finding) bool {
	for _, f := range fs {
		if f.Status == "fail" {
			return true
		}
	}
	return false
}
