package inventory

import (
	"bytes"
	"context"
	"database/sql"
	"encoding/json"
	"os"
	"os/exec"
	"path/filepath"
	"reflect"
	"runtime"
	"testing"
	"time"
)

func statePath(t *testing.T) string {
	t.Helper()
	if !supported() {
		t.Skip("qualified only darwin/arm64")
	}
	base, e := filepath.EvalSymlinks(t.TempDir())
	if e != nil {
		t.Fatal(e)
	}
	return filepath.Join(base, "state")
}
func mustInit(t *testing.T) string {
	t.Helper()
	p := statePath(t)
	if _, e := Init(p); e != nil {
		t.Fatal(e)
	}
	return p
}

type fileFact struct {
	Mode os.FileMode
	Size int64
	Data string
}

func facts(t *testing.T, p string) map[string]fileFact {
	t.Helper()
	entries, e := os.ReadDir(p)
	if e != nil {
		t.Fatal(e)
	}
	result := map[string]fileFact{}
	for _, entry := range entries {
		b, e := os.ReadFile(filepath.Join(p, entry.Name()))
		if e != nil {
			t.Fatal(e)
		}
		st, e := entry.Info()
		if e != nil {
			t.Fatal(e)
		}
		result[entry.Name()] = fileFact{st.Mode(), st.Size(), string(b)}
	}
	return result
}
func TestCRUDReopenAndReadPurity(t *testing.T) {
	p := mustInit(t)
	a := exampleTarget(t)
	b := a
	b.ID = "beta"
	b.CredentialRef = "cred_other"
	if _, e := Mutate(p, "add", a.ID, a, 0); e != nil {
		t.Fatal(e)
	}
	if _, e := Mutate(p, "add", b.ID, b, 1); e != nil {
		t.Fatal(e)
	}
	before := facts(t, p)
	for i := 0; i < 3; i++ {
		s, e := List(p)
		if e != nil || s.Generation != 2 || len(s.Targets) != 2 {
			t.Fatalf("reopen: %+v %v", s, e)
		}
		if !reflect.DeepEqual(before, facts(t, p)) {
			t.Fatal("reader changed files")
		}
	}
	a.SSH.Port = 2222
	s, e := Mutate(p, "update", a.ID, a, 2)
	if e != nil || s.Targets[1] != b || s.Generation != 3 {
		t.Fatal("target isolation", e)
	}
	before = facts(t, p)
	for _, tc := range []struct {
		action, id string
		target     Target
		generation int64
		want       error
	}{{"add", "alpha", a, 3, Refused}, {"remove", "missing", Target{}, 3, Refused}, {"update", "alpha", a, 3, Refused}, {"remove", "alpha", Target{}, 2, Conflict}} {
		if _, e := Mutate(p, tc.action, tc.id, tc.target, tc.generation); e != tc.want {
			t.Fatalf("refusal: %v", e)
		}
		if !reflect.DeepEqual(before, facts(t, p)) {
			t.Fatal("precommit refusal changed files")
		}
	}
	if _, e := Mutate(p, "remove", "alpha", Target{}, 3); e != nil {
		t.Fatal(e)
	}
	s, e = List(p)
	if e != nil || s.Generation != 4 || len(s.Targets) != 1 || s.Targets[0] != b {
		t.Fatal("remove", e)
	}
	before = facts(t, p)
	if _, e := Init(p); e != Refused {
		t.Fatal("reinit", e)
	}
	if !reflect.DeepEqual(before, facts(t, p)) {
		t.Fatal("reinit changed files")
	}
}
func TestRefuseSidecarsModesLinksAndCorruption(t *testing.T) {
	for _, name := range []string{"inventory.db-journal", "inventory.db-wal", "inventory.db-shm", "unexpected"} {
		t.Run(name, func(t *testing.T) {
			p := mustInit(t)
			if e := os.WriteFile(filepath.Join(p, name), []byte("preserve"), 0600); e != nil {
				t.Fatal(e)
			}
			before := facts(t, p)
			if _, e := List(p); e != Recovery {
				t.Fatal(e)
			}
			if !reflect.DeepEqual(before, facts(t, p)) {
				t.Fatal("recovery modified bytes")
			}
		})
	}
	for _, name := range []string{"inventory.db", "inventory.lock"} {
		t.Run("mode-"+name, func(t *testing.T) {
			p := mustInit(t)
			f := filepath.Join(p, name)
			if e := os.Chmod(f, 0644); e != nil {
				t.Fatal(e)
			}
			before := facts(t, p)
			if _, e := List(p); e != UnsafePath {
				t.Fatal(e)
			}
			if !reflect.DeepEqual(before, facts(t, p)) {
				t.Fatal("mode repaired")
			}
		})
		t.Run("hardlink-"+name, func(t *testing.T) {
			p := mustInit(t)
			if e := os.Link(filepath.Join(p, name), filepath.Join(filepath.Dir(p), "other")); e != nil {
				t.Fatal(e)
			}
			if _, e := List(p); e != UnsafePath {
				t.Fatal(e)
			}
		})
	}
	t.Run("symlink", func(t *testing.T) {
		p := mustInit(t)
		alias := filepath.Join(filepath.Dir(p), "alias")
		if e := os.Symlink(p, alias); e != nil {
			t.Fatal(e)
		}
		if _, e := List(alias); e != UnsafePath {
			t.Fatal(e)
		}
	})
	t.Run("directory-mode", func(t *testing.T) {
		p := mustInit(t)
		if e := os.Chmod(p, 0755); e != nil {
			t.Fatal(e)
		}
		if _, e := List(p); e != UnsafePath {
			t.Fatal(e)
		}
	})
	t.Run("corrupt", func(t *testing.T) {
		p := mustInit(t)
		f := filepath.Join(p, "inventory.db")
		if e := os.WriteFile(f, []byte("not sqlite"), 0600); e != nil {
			t.Fatal(e)
		}
		before := facts(t, p)
		if _, e := List(p); e == nil {
			t.Fatal("accepted corrupt")
		}
		if !reflect.DeepEqual(before, facts(t, p)) {
			t.Fatal("corruption changed")
		}
	})
	t.Run("missing-lock", func(t *testing.T) {
		p := mustInit(t)
		if e := os.Remove(filepath.Join(p, "inventory.lock")); e != nil {
			t.Fatal(e)
		}
		if _, e := List(p); e != UnsafePath {
			t.Fatal(e)
		}
		if _, e := os.Lstat(filepath.Join(p, "inventory.lock")); !os.IsNotExist(e) {
			t.Fatal("reader created lock")
		}
	})
}
func editDB(t *testing.T, p, statement string, args ...any) {
	t.Helper()
	u := "file:" + filepath.Join(p, "inventory.db") + "?mode=rw"
	db, e := sql.Open("inventory-sqlite", u)
	if e != nil {
		t.Fatal(e)
	}
	defer db.Close()
	db.SetMaxOpenConns(1)
	if _, e = db.Exec("PRAGMA writable_schema=ON"); e != nil {
		t.Fatal(e)
	}
	if _, e = db.Exec(statement, args...); e != nil {
		t.Fatal(e)
	}
}
func TestPhysicalSchemaAndBlobRefusal(t *testing.T) {
	for _, variant := range []string{"extra-schema", "noncanonical", "future-body", "header-mismatch", "text-blob"} {
		t.Run(variant, func(t *testing.T) {
			p := mustInit(t)
			switch variant {
			case "extra-schema":
				editDB(t, p, "CREATE TABLE extra(value TEXT) STRICT")
			case "noncanonical":
				editDB(t, p, "UPDATE inventory SET snapshot=?", []byte(` {"schemaVersion":1,"generation":0,"targets":[]}`))
			case "future-body":
				editDB(t, p, "UPDATE inventory SET snapshot=?", []byte(`{"schemaVersion":2,"generation":0,"targets":[]}`))
			case "header-mismatch":
				editDB(t, p, "UPDATE inventory SET generation=1")
			case "text-blob":
				editDB(t, p, "UPDATE sqlite_schema SET sql=replace(sql,'snapshot BLOB','snapshot ANY') WHERE name='inventory'")
				editDB(t, p, "UPDATE inventory SET snapshot=?", `{"schemaVersion":1,"generation":0,"targets":[]}`)
				editDB(t, p, "UPDATE sqlite_schema SET sql=replace(sql,'snapshot ANY','snapshot BLOB') WHERE name='inventory'")
			}
			before := facts(t, p)
			if _, e := List(p); e == nil {
				t.Fatal("invalid storage accepted")
			}
			a := exampleTarget(t)
			if _, e := Mutate(p, "add", a.ID, a, 0); e == nil {
				t.Fatal("writer bypassed diagnosis")
			}
			if !reflect.DeepEqual(before, facts(t, p)) {
				t.Fatal("invalid storage modified")
			}
		})
	}
}
func chmodACL(t *testing.T, p, entry string) {
	t.Helper()
	// Registered after TempDir, so test ACLs are removed before RemoveAll.
	t.Cleanup(func() {
		if e := exec.Command("/bin/chmod", "-N", p).Run(); e != nil {
			t.Error("remove owned fixture ACL", e)
		}
	})
	cmd := exec.Command("/bin/chmod", "+a", entry, p)
	if output, e := cmd.CombinedOutput(); e != nil {
		t.Fatalf("owned fixture ACL: %v %s", e, output)
	}
}
func TestACLRefusalAndDenyAcceptance(t *testing.T) {
	for _, object := range []string{"", "inventory.db", "inventory.lock"} {
		t.Run("allow-"+object, func(t *testing.T) {
			p := mustInit(t)
			f := p
			if object != "" {
				f = filepath.Join(p, object)
			}
			chmodACL(t, f, "everyone allow read")
			before := facts(t, p)
			if _, e := List(p); e != UnsafePath {
				t.Fatal(e)
			}
			if !reflect.DeepEqual(before, facts(t, p)) {
				t.Fatal("ACL state changed")
			}
		})
	}
	t.Run("writable-ancestor", func(t *testing.T) {
		p := mustInit(t)
		chmodACL(t, filepath.Dir(p), "everyone allow add_file")
		if _, e := List(p); e != UnsafePath {
			t.Fatal(e)
		}
	})
	t.Run("deny-only", func(t *testing.T) {
		p := mustInit(t)
		chmodACL(t, p, "everyone deny delete")
		if _, e := List(p); e != nil {
			t.Fatal(e)
		}
	})
}
func TestUnsupportedPlatformBeforeState(t *testing.T) {
	if runtime.GOOS == "darwin" && runtime.GOARCH == "arm64" {
		t.Skip("other platform test")
	}
	p := filepath.Join(t.TempDir(), "state")
	if _, e := Init(p); e != Unsupported {
		t.Fatal(e)
	}
	if _, e := os.Lstat(p); !os.IsNotExist(e) {
		t.Fatal("created state")
	}
}
func TestCASProcessHelper(t *testing.T) {
	if os.Getenv("EASYNET_INVENTORY_CAS_HELPER") != "1" {
		return
	}
	var target Target
	if json.Unmarshal([]byte(targetJSON), &target) != nil {
		os.Exit(4)
	}
	_, e := Mutate(os.Getenv("EASYNET_INVENTORY_CAS_PATH"), "add", target.ID, target, 0)
	if e == nil {
		os.Exit(0)
	}
	if e == Conflict {
		os.Exit(3)
	}
	os.Exit(4)
}
func TestIndependentProcessCAS(t *testing.T) {
	p := mustInit(t)
	ctx, cancel := context.WithTimeout(context.Background(), 15*time.Second)
	t.Cleanup(cancel)
	commands := make([]*exec.Cmd, 2)
	waited := make([]bool, 2)
	t.Cleanup(func() {
		for i, cmd := range commands {
			if cmd != nil && cmd.Process != nil && !waited[i] {
				_ = cmd.Process.Kill()
				_ = cmd.Wait()
				waited[i] = true
			}
		}
	})
	for i := range commands {
		cmd := exec.CommandContext(ctx, os.Args[0], "-test.run=^TestCASProcessHelper$")
		cmd.Env = append(os.Environ(), "EASYNET_INVENTORY_CAS_HELPER=1", "EASYNET_INVENTORY_CAS_PATH="+p)
		commands[i] = cmd
		if e := cmd.Start(); e != nil {
			t.Fatal("start CAS helper", e)
		}
	}
	success, conflict := 0, 0
	var unexpected error
	for i, cmd := range commands {
		e := cmd.Wait()
		waited[i] = true
		if e == nil {
			success++
		} else if exit, ok := e.(*exec.ExitError); ok && exit.ExitCode() == 3 {
			conflict++
		} else {
			unexpected = e
		}
	}
	if unexpected != nil {
		t.Fatal("CAS helper", unexpected)
	}
	if success != 1 || conflict != 1 {
		t.Fatalf("CAS winners %d conflicts %d", success, conflict)
	}
	snapshot, e := List(p)
	if e != nil || snapshot.Generation != 1 || len(snapshot.Targets) != 1 {
		t.Fatal("CAS persistence", e)
	}
}
func TestCleanPathRefusal(t *testing.T) {
	if !supported() {
		t.Skip("qualified only")
	}
	for _, p := range []string{"relative", "/private/tmp/../tmp/state", "/private/tmp/state/", "/private/tmp/state\x00suffix"} {
		if _, e := Init(p); e != UnsafePath {
			t.Fatalf("path refusal %v", e)
		}
	}
}
func TestBoundedBlob(t *testing.T) {
	p := mustInit(t)
	editDB(t, p, "UPDATE inventory SET snapshot=?", bytes.Repeat([]byte(" "), MaxSnapshot+1))
	before := facts(t, p)
	if _, e := List(p); e == nil {
		t.Fatal("oversize accepted")
	}
	if !reflect.DeepEqual(before, facts(t, p)) {
		t.Fatal("changed bounded fixture")
	}
}

func TestWALHeaderWithoutSidecarsIsPreserved(t *testing.T) {
	p := mustInit(t)
	editDB(t, p, "PRAGMA journal_mode=WAL")
	before := facts(t, p)
	if len(before) != 2 {
		t.Fatal("fixture unexpectedly retained WAL sidecars")
	}
	header := before["inventory.db"].Data
	if len(header) < 20 || header[18] != 2 || header[19] != 2 {
		t.Fatal("fixture not WAL")
	}
	if _, e := List(p); e != Recovery {
		t.Fatal(e)
	}
	a := exampleTarget(t)
	if _, e := Mutate(p, "add", a.ID, a, 0); e != Recovery {
		t.Fatal(e)
	}
	if !reflect.DeepEqual(before, facts(t, p)) {
		t.Fatal("WAL refusal touched state")
	}
}

func TestTransactionFailureConfirmation(t *testing.T) {
	for _, tc := range []struct {
		name       string
		fault      storageFaults
		want       error
		generation int64
	}{
		{"rollback-confirmed", storageFaults{beforeCommit: true}, Storage, 0},
		{"rollback-unconfirmed", storageFaults{beforeCommit: true, rollback: true}, CommitUnknown, 0},
		{"close-unconfirmed-after-write", storageFaults{beforeCommit: true, close: true}, CommitUnknown, 0},
		{"commit-unconfirmed", storageFaults{commit: true}, CommitUnknown, 1},
		{"close-unconfirmed-after-commit", storageFaults{close: true}, CommitUnknown, 1},
	} {
		t.Run(tc.name, func(t *testing.T) {
			p := mustInit(t)
			before := facts(t, p)
			held, e := acquire(p)
			if e != nil {
				t.Fatal(e)
			}
			held.faults = &tc.fault
			a := exampleTarget(t)
			_, e = writeSnapshot(held, false, "add", a.ID, a, 0)
			closed := held.close()
			if closed != nil {
				t.Fatal(closed)
			}
			if e != tc.want {
				t.Fatalf("confirmation %v want %v", e, tc.want)
			}
			snapshot, e := List(p)
			if e != nil || snapshot.Generation != tc.generation {
				t.Fatal("reconcile", e)
			}
			if tc.generation == 0 && !reflect.DeepEqual(before, facts(t, p)) {
				t.Fatal("rollback did not preserve files")
			}
		})
	}
}

func TestFileSymlinkAndEmptyDatabaseRefusal(t *testing.T) {
	for _, name := range []string{"inventory.db", "inventory.lock"} {
		t.Run(name, func(t *testing.T) {
			p := mustInit(t)
			path := filepath.Join(p, name)
			destination := filepath.Join(filepath.Dir(p), "saved")
			if e := os.Rename(path, destination); e != nil {
				t.Fatal(e)
			}
			if e := os.Symlink(destination, path); e != nil {
				t.Fatal(e)
			}
			if _, e := List(p); e != UnsafePath {
				t.Fatal(e)
			}
		})
	}
	t.Run("existing-empty", func(t *testing.T) {
		p := mustInit(t)
		if e := os.Truncate(filepath.Join(p, "inventory.db"), 0); e != nil {
			t.Fatal(e)
		}
		before := facts(t, p)
		if _, e := List(p); e != InvalidStore {
			t.Fatal(e)
		}
		if !reflect.DeepEqual(before, facts(t, p)) {
			t.Fatal("empty file repaired")
		}
	})
}

func TestEmptyACLAndDenyOnlyObjects(t *testing.T) {
	if !supported() {
		t.Skip("qualified Darwin ACL platform")
	}
	base, e := filepath.EvalSymlinks(t.TempDir())
	if e != nil {
		t.Fatal(e)
	}
	directory := filepath.Join(base, "private")
	if e = os.Mkdir(directory, 0700); e != nil {
		t.Fatal(e)
	}
	file := filepath.Join(directory, "file")
	if e = os.WriteFile(file, nil, 0600); e != nil {
		t.Fatal(e)
	}
	for _, object := range []struct {
		path string
		dir  bool
	}{{directory, true}, {file, false}} {
		if e = exec.Command("/bin/chmod", "-N", object.path).Run(); e != nil {
			t.Fatal("prepare empty fixture ACL", e)
		}
		if e = checkObject(object.path, false, object.dir); e != nil {
			t.Fatal("absent ACL must be accepted", e)
		}
	}
	if e = checkObject(filepath.Join(directory, "missing"), false, false); e != UnsafePath {
		t.Fatal("absent ACL must not conceal missing object", e)
	}
	chmodACL(t, file, "everyone deny delete")
	if e = checkObject(file, false, false); e != nil {
		t.Fatal("deny-only ACL must be accepted", e)
	}
}
