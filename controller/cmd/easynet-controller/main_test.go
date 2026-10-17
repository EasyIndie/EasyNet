package main

import (
	"bytes"
	"context"
	"errors"
	"os"
	"os/exec"
	"path/filepath"
	"runtime"
	"testing"
	"time"
)

type failingWriter struct{}

func (failingWriter) Write([]byte) (int, error) {
	return 0, errors.New("private writer failure")
}

func TestVersion(t *testing.T) {
	want, err := os.ReadFile(filepath.Join("testdata", "version.txt"))
	if err != nil {
		t.Fatal("read version fixture")
	}
	var out, errOut bytes.Buffer
	if code := run([]string{"--version"}, &out, &errOut); code != 0 {
		t.Fatalf("exit = %d, want 0", code)
	}
	if !bytes.Equal(out.Bytes(), want) {
		t.Fatalf("stdout = %q, want fixture %q", out.Bytes(), want)
	}
	if errOut.Len() != 0 {
		t.Fatalf("stderr = %q, want empty", errOut.String())
	}
}

func TestInvalidArguments(t *testing.T) {
	cases := []struct {
		name string
		args []string
	}{
		{name: "no arguments"},
		{name: "unknown", args: []string{"--unknown"}},
		{name: "extra argument", args: []string{"--version", "extra"}},
	}
	for _, tc := range cases {
		t.Run(tc.name, func(t *testing.T) {
			var out, errOut bytes.Buffer
			if code := run(tc.args, &out, &errOut); code != 2 {
				t.Fatalf("exit = %d, want 2", code)
			}
			if out.Len() != 0 {
				t.Fatalf("stdout = %q, want empty", out.String())
			}
			if errOut.String() != usage {
				t.Fatalf("stderr = %q, want fixed usage %q", errOut.String(), usage)
			}
			for _, arg := range tc.args {
				if arg == "--version" {
					continue
				}
				if bytes.Contains(errOut.Bytes(), []byte(arg)) {
					t.Fatalf("stderr echoed argument %q", arg)
				}
			}
		})
	}
}

func TestVersionOutputFailureIsRedacted(t *testing.T) {
	var errOut bytes.Buffer
	if code := run([]string{"--version"}, failingWriter{}, &errOut); code != 1 {
		t.Fatalf("exit = %d, want 1", code)
	}
	if errOut.Len() != 0 {
		t.Fatalf("stderr = %q, want empty", errOut.String())
	}
}

func TestInventorySyntaxRefusal(t *testing.T) {
	for _, args := range [][]string{
		{"--state-dir", "/not-opened", "target", "add", "--expected-generation", "-1"},
		{"--state-dir", "/not-opened", "target", "add", "--expected-generation", "01"},
		{"--state-dir", "/not-opened", "target", "remove", "alpha", "--expected-generation", "9223372036854775807"},
		{"--state-dir", "/not-opened", "target", "update", "alpha", "--expected-generation", "0"},
	} {
		var out, errOut bytes.Buffer
		code := runInput(args, bytes.NewBufferString(`{"id":"private-input"}`), &out, &errOut)
		if code != 1 || out.Len() != 0 || errOut.String() != "invalid-input\n" {
			t.Fatalf("invalid syntax: %d %q %q", code, out.String(), errOut.String())
		}
	}
}
func TestInventoryCLIAndOutputUnknown(t *testing.T) {
	if runtime.GOOS != "darwin" || runtime.GOARCH != "arm64" {
		t.Skip("qualified inventory platform")
	}
	base, e := filepath.EvalSymlinks(t.TempDir())
	if e != nil {
		t.Fatal(e)
	}
	path := filepath.Join(base, "state")
	var out, errOut bytes.Buffer
	if code := runInput([]string{"--state-dir", path, "init"}, bytes.NewReader(nil), &out, &errOut); code != 0 || out.String() != `{"schemaVersion":1,"generation":0,"targets":[]}`+"\n" {
		t.Fatalf("init %d %q", code, errOut.String())
	}
	input := `{"id":"alpha","kind":"ExistingServer","ssh":{"host":"example.com","port":22,"user":"root"},"credentialRef":"cred_demo","privilege":{"mode":"effective-root"}}`
	errOut.Reset()
	if code := runInput([]string{"--state-dir", path, "target", "add", "--expected-generation", "0"}, bytes.NewBufferString(input), failingWriter{}, &errOut); code != 1 || errOut.String() != "commit-unknown\n" {
		t.Fatalf("output failure %d %q", code, errOut.String())
	}
	out.Reset()
	errOut.Reset()
	if code := runInput([]string{"--state-dir", path, "target", "list"}, bytes.NewReader(nil), &out, &errOut); code != 0 || !bytes.Contains(out.Bytes(), []byte(`"generation":1`)) || !bytes.Contains(out.Bytes(), []byte(`"id":"alpha"`)) {
		t.Fatal("reconcile committed result", code, errOut.String())
	}
}

func TestClosedPipeMainHelper(t *testing.T) {
	if os.Getenv("EASYNET_INVENTORY_PIPE_HELPER") != "1" {
		return
	}
	os.Args = []string{"easynet-controller", "--state-dir", os.Getenv("EASYNET_INVENTORY_PIPE_PATH"), "init"}
	main()
}
func TestCommittedInitClosedStdoutPipe(t *testing.T) {
	if runtime.GOOS != "darwin" || runtime.GOARCH != "arm64" {
		t.Skip("qualified inventory platform")
	}
	base, e := filepath.EvalSymlinks(t.TempDir())
	if e != nil {
		t.Fatal(e)
	}
	path := filepath.Join(base, "state")
	reader, writer, e := os.Pipe()
	if e != nil {
		t.Fatal(e)
	}
	defer writer.Close()
	if e = reader.Close(); e != nil {
		t.Fatal(e)
	}
	ctx, cancel := context.WithTimeout(context.Background(), 15*time.Second)
	defer cancel()
	cmd := exec.CommandContext(ctx, os.Args[0], "-test.run=^TestClosedPipeMainHelper$")
	cmd.Env = append(os.Environ(), "EASYNET_INVENTORY_PIPE_HELPER=1", "EASYNET_INVENTORY_PIPE_PATH="+path)
	var stderr bytes.Buffer
	cmd.Stderr = &stderr
	cmd.Stdout = writer
	e = cmd.Run()
	exit, ok := e.(*exec.ExitError)
	if !ok || exit.ExitCode() != 1 || stderr.String() != "commit-unknown\n" {
		t.Fatalf("closed stdout: %v stderr %q", e, stderr.String())
	}
	var out, errOut bytes.Buffer
	if code := runInput([]string{"--state-dir", path, "target", "list"}, bytes.NewReader(nil), &out, &errOut); code != 0 || out.String() != `{"schemaVersion":1,"generation":0,"targets":[]}`+"\n" {
		t.Fatalf("reconcile closed pipe: %d %q %q", code, out.String(), errOut.String())
	}
}
