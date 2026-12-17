package privatepath

import (
	"net"
	"os"
	"os/exec"
	"path/filepath"
	"runtime"
	"testing"
)

func privateFixture(t *testing.T) string {
	t.Helper()
	if runtime.GOOS != "darwin" || runtime.GOARCH != "arm64" || os.Getuid() == 0 {
		t.Skip("qualified ordinary-user Darwin platform")
	}
	p, e := os.MkdirTemp("/private/tmp", "easynet-privatepath-")
	if e != nil {
		t.Fatal(e)
	}
	t.Cleanup(func() { _ = os.RemoveAll(p) })
	if e = os.Chmod(p, 0700); e != nil {
		t.Fatal(e)
	}
	return p
}
func TestSocketGuardPreservesPrivateObjectRules(t *testing.T) {
	base := privateFixture(t)
	path := filepath.Join(base, "agent.sock")
	listener, e := net.Listen("unix", path)
	if e != nil {
		t.Fatal(e)
	}
	defer listener.Close()
	if e = os.Chmod(path, 0600); e != nil {
		t.Fatal(e)
	}
	if CheckPath(path) != nil || CheckObject(base, false, Directory) != nil || CheckObject(path, false, Socket) != nil {
		t.Fatal("private socket refused")
	}
	before, e := os.Lstat(path)
	if e != nil {
		t.Fatal(e)
	}
	for _, mode := range []os.FileMode{0604, 0620, 0660, os.ModeSticky | 0600} {
		if e = os.Chmod(path, mode); e != nil {
			t.Fatal(e)
		}
		if CheckObject(path, false, Socket) != Unsafe {
			t.Fatal("unsafe socket mode accepted", mode)
		}
	}
	if e = os.Chmod(path, 0600); e != nil {
		t.Fatal(e)
	}
	link := filepath.Join(base, "link")
	if e = os.Symlink(path, link); e != nil {
		t.Fatal(e)
	}
	if CheckObject(link, false, Socket) != Unsafe {
		t.Fatal("socket symlink accepted")
	}
	file := filepath.Join(base, "file")
	if e = os.WriteFile(file, []byte("fixture"), 0600); e != nil {
		t.Fatal(e)
	}
	if CheckObject(file, false, Socket) != Unsafe || CheckObject(path, false, File) != Unsafe {
		t.Fatal("object kinds confused")
	}
	if e = os.Chmod(base, 0755); e != nil {
		t.Fatal(e)
	}
	if CheckObject(base, false, Directory) != Unsafe {
		t.Fatal("non-private parent accepted")
	}
	if e = os.Chmod(base, 0700); e != nil {
		t.Fatal(e)
	}
	// Replacing a valid socket leaves different identity facts for the caller's
	// before/after guard, even though the replacement is itself private.
	replacementPath := filepath.Join(base, "replacement.sock")
	replacement, e := net.Listen("unix", replacementPath)
	if e != nil {
		t.Fatal(e)
	}
	defer replacement.Close()
	if e = listener.Close(); e != nil {
		t.Fatal(e)
	}
	if e = os.Rename(replacementPath, path); e != nil {
		t.Fatal(e)
	}
	if e = os.Chmod(path, 0600); e != nil {
		t.Fatal(e)
	}
	after, e := os.Lstat(path)
	if e != nil {
		t.Fatal(e)
	}
	if os.SameFile(before, after) {
		t.Fatal("replacement reused identity")
	}
}
func TestSocketACLRefusal(t *testing.T) {
	base := privateFixture(t)
	path := filepath.Join(base, "agent.sock")
	listener, e := net.Listen("unix", path)
	if e != nil {
		t.Fatal(e)
	}
	t.Cleanup(func() { _ = listener.Close() })
	if e = os.Chmod(path, 0600); e != nil {
		t.Fatal(e)
	}
	// Same native ACL guard used by accepted inventory; only owned fixture ACLs.
	t.Cleanup(func() {
		if e := exec.Command("/bin/chmod", "-N", path).Run(); e != nil && !os.IsNotExist(e) {
			t.Error(e)
		}
	})
	if b, e := exec.Command("/bin/chmod", "+a", "everyone allow read", path).CombinedOutput(); e != nil {
		t.Fatalf("fixture ACL: %v %s", e, b)
	}
	if CheckObject(path, false, Socket) != Unsafe {
		t.Fatal("allow ACL accepted")
	}
}
