package inventory

/*
#include <stdlib.h>
#ifdef __APPLE__
#include <sys/types.h>
#include <sys/acl.h>
#include <sys/file.h>
#include <sys/stat.h>
#include <unistd.h>
#include <errno.h>
#include <fcntl.h>
static int private_acl(const char *path, int ancestor) {
 // acl_get_file returns NULL/ENOENT for an absent ACL property as well as
 // missing paths. Query the property after a successful metadata read instead.
 filesec_t security = filesec_init();
 if (!security) return -1;
 struct stat metadata;
 int present = 0;
 if (lstatx_np(path, &metadata, security) != 0 ||
     filesec_query_property(security, FILESEC_ACL, &present) != 0) {
  filesec_free(security); return -1;
 }
 if (!present) { filesec_free(security); return 0; }
 acl_t acl = NULL;
 int result = filesec_get_property(security, FILESEC_ACL, &acl);
 filesec_free(security);
 if (result != 0 || !acl) return -1;
 if (acl_valid(acl) != 0) { acl_free(acl); return -1; }
 acl_entry_t entry;
 int index = ACL_FIRST_ENTRY;
 for (;;) {
  errno = 0;
  if (acl_get_entry(acl, index, &entry) != 0) {
   int ok = errno == EINVAL; acl_free(acl); return ok ? 0 : -1;
  }
  index = ACL_NEXT_ENTRY;
  acl_tag_t tag;
  if (acl_get_tag_type(entry, &tag) != 0) { acl_free(acl); return -1; }
  acl_permset_mask_t mask;
  const acl_permset_mask_t reads = ACL_READ_DATA | ACL_EXECUTE | ACL_READ_ATTRIBUTES |
    ACL_READ_EXTATTRIBUTES | ACL_READ_SECURITY | ACL_SYNCHRONIZE;
  const acl_permset_mask_t writes = ACL_WRITE_DATA | ACL_APPEND_DATA | ACL_DELETE |
    ACL_DELETE_CHILD | ACL_WRITE_ATTRIBUTES | ACL_WRITE_EXTATTRIBUTES |
    ACL_WRITE_SECURITY | ACL_CHANGE_OWNER;
  if (acl_get_permset_mask_np(entry, &mask) != 0 || (mask & ~(reads | writes))) {
   acl_free(acl); return -1;
  }
  if (tag == ACL_EXTENDED_DENY) continue;
  if (tag != ACL_EXTENDED_ALLOW || !ancestor || (mask & writes)) { acl_free(acl); return -1; }
 }
}
static int owned(const char *path, int ancestor, int directory) {
 struct stat st;
 if (lstat(path, &st) != 0 || S_ISLNK(st.st_mode)) return -1;
 if (directory ? !S_ISDIR(st.st_mode) : !S_ISREG(st.st_mode)) return -1;
 if (ancestor) {
  if (st.st_uid != 0 && st.st_uid != getuid()) return -1;
  if (st.st_mode & 0022) {
   if (st.st_uid != 0 || !(st.st_mode & S_ISVTX) || !(st.st_mode & 0002)) return -1;
  }
 } else {
  if (st.st_uid != getuid() || (st.st_mode & 07777) != (directory ? 0700 : 0600)) return -1;
  if (!directory && st.st_nlink != 1) return -1;
 }
 return private_acl(path, ancestor);
}
static int take_lock(int fd) { return flock(fd, LOCK_EX | LOCK_NB); }
static int release_lock(int fd) { return flock(fd, LOCK_UN); }
#else
static int owned(const char *path, int ancestor, int directory) { return -1; }
static int take_lock(int fd) { return -1; }
static int release_lock(int fd) { return -1; }
#endif
*/
import "C"

import (
	"context"
	"database/sql"
	"database/sql/driver"
	"io"
	"net/url"
	"os"
	"path/filepath"
	"runtime"
	"strings"
	"time"
	"unsafe"

	sqlite3 "github.com/mattn/go-sqlite3"
)

const physicalSchema = "CREATE TABLE inventory (singleton INTEGER PRIMARY KEY CHECK(singleton=1), schema_version INTEGER NOT NULL CHECK(schema_version=1), generation INTEGER NOT NULL CHECK(generation>=0 AND generation<=9223372036854775806), snapshot BLOB NOT NULL) STRICT"
const maxDatabase = 4 << 20

func init() {
	sql.Register("inventory-sqlite", &sqlite3.SQLiteDriver{ConnectHook: func(conn *sqlite3.SQLiteConn) error {
		rows, e := conn.Query("SELECT sqlite_version(), sqlite_compileoption_used('OMIT_LOAD_EXTENSION')", nil)
		if e != nil {
			return Unsupported
		}
		defer rows.Close()
		values := make([]driver.Value, 2)
		if rows.Next(values) != nil || values[0] != "3.53.4" || values[1] != int64(1) {
			return Unsupported
		}
		if rows.Next(values) != io.EOF {
			return Unsupported
		}
		return nil
	}})
}
func supported() bool {
	return runtime.GOOS == "darwin" && runtime.GOARCH == "arm64" && os.Getuid() > 0 && os.Getuid() == os.Geteuid()
}
func checkObject(path string, ancestor, directory bool) error {
	c := C.CString(path)
	defer C.free(unsafe.Pointer(c))
	a, d := 0, 0
	if ancestor {
		a = 1
	}
	if directory {
		d = 1
	}
	if C.owned(c, C.int(a), C.int(d)) != 0 {
		return UnsafePath
	}
	return nil
}
func checkPath(path string) error {
	if path == "" || !filepath.IsAbs(path) || filepath.Clean(path) != path || strings.ContainsRune(path, 0) || path == string(filepath.Separator) {
		return UnsafePath
	}
	for p := filepath.Dir(path); ; p = filepath.Dir(p) {
		if e := checkObject(p, true, true); e != nil {
			return e
		}
		if p == filepath.Dir(p) {
			break
		}
	}
	return nil
}

// storageFaults only simulates lost local confirmations in package tests.
type storageFaults struct{ beforeCommit, rollback, close, commit bool }
type heldState struct {
	faults    *storageFaults
	initial   bool
	path      string
	dir, lock *os.File
}

func (s *heldState) close() error {
	var failed bool
	if s.lock != nil {
		if C.release_lock(C.int(s.lock.Fd())) != 0 {
			failed = true
		}
		if s.lock.Close() != nil {
			failed = true
		}
	}
	if s.dir != nil && s.dir.Close() != nil {
		failed = true
	}
	if failed {
		return Storage
	}
	return nil
}
func sameFile(file *os.File, path string) bool {
	a, e := file.Stat()
	if e != nil {
		return false
	}
	b, e := os.Lstat(path)
	return e == nil && os.SameFile(a, b)
}
func (s *heldState) check() error {
	if checkPath(s.path) != nil || checkObject(s.path, false, true) != nil || !sameFile(s.dir, s.path) {
		return UnsafePath
	}
	if checkObject(filepath.Join(s.path, "inventory.lock"), false, false) != nil || !sameFile(s.lock, filepath.Join(s.path, "inventory.lock")) {
		return UnsafePath
	}
	entries, e := os.ReadDir(s.path)
	if e != nil {
		return UnsafePath
	}
	if len(entries) != 2 {
		return Recovery
	}
	for _, entry := range entries {
		if entry.Name() != "inventory.db" && entry.Name() != "inventory.lock" {
			return Recovery
		}
	}
	dbPath := filepath.Join(s.path, "inventory.db")
	if e := checkObject(dbPath, false, false); e != nil {
		return e
	}
	st, e := os.Lstat(dbPath)
	if e != nil {
		return UnsafePath
	}
	if st.Size() > maxDatabase {
		return InvalidStore
	}
	return nil
}
func acquire(path string) (*heldState, error) {
	if !supported() {
		return nil, Unsupported
	}
	if e := checkPath(path); e != nil {
		return nil, e
	}
	if e := checkObject(path, false, true); e != nil {
		return nil, e
	}
	s := &heldState{path: path}
	var e error
	s.dir, e = os.Open(path)
	if e != nil {
		return nil, UnsafePath
	}
	// Existing reads must never create a lock or database.
	if e = checkObject(filepath.Join(path, "inventory.lock"), false, false); e != nil {
		s.close()
		return nil, e
	}
	s.lock, e = os.OpenFile(filepath.Join(path, "inventory.lock"), os.O_RDWR, 0)
	if e != nil {
		s.close()
		return nil, UnsafePath
	}
	deadline := time.Now().Add(2 * time.Second)
	for C.take_lock(C.int(s.lock.Fd())) != 0 {
		if time.Now().After(deadline) {
			s.close()
			return nil, Busy
		}
		time.Sleep(10 * time.Millisecond)
	}
	if e = s.check(); e != nil {
		s.close()
		return nil, e
	}
	return s, nil
}

// Inspect the persistent journaling mode before SQLite can touch a WAL database.
func (s *heldState) header(allowEmpty bool) error {
	path := filepath.Join(s.path, "inventory.db")
	f, e := os.Open(path)
	if e != nil {
		return UnsafePath
	}
	st, e := f.Stat()
	if e != nil {
		f.Close()
		return UnsafePath
	}
	if !sameFile(f, path) {
		f.Close()
		return UnsafePath
	}
	if allowEmpty && st.Size() == 0 {
		if f.Close() != nil {
			return Storage
		}
		return nil
	}
	header := make([]byte, 100)
	_, readErr := io.ReadFull(f, header)
	closeErr := f.Close()
	if readErr != nil || closeErr != nil || string(header[:16]) != "SQLite format 3\x00" {
		return InvalidStore
	}
	if header[18] != 1 || header[19] != 1 {
		return Recovery
	}
	return nil
}
func (s *heldState) connect(write bool) (*sql.DB, *sql.Conn, error) {
	if e := s.check(); e != nil {
		return nil, nil, e
	}
	if e := s.header(write && s.initial); e != nil {
		return nil, nil, e
	}
	s.initial = false
	mode := "ro"
	if write {
		mode = "rw"
	}
	u := url.URL{Scheme: "file", Path: filepath.Join(s.path, "inventory.db")}
	q := u.Query()
	q.Set("mode", mode)
	u.RawQuery = q.Encode()
	db, e := sql.Open("inventory-sqlite", u.String())
	if e != nil {
		return nil, nil, Storage
	}
	db.SetMaxOpenConns(1)
	db.SetMaxIdleConns(1)
	conn, e := db.Conn(context.Background())
	if e != nil {
		db.Close()
		if e == Unsupported {
			return nil, nil, Unsupported
		}
		return nil, nil, InvalidStore
	}
	return db, conn, nil
}
func closeConnection(db *sql.DB, conn *sql.Conn) error {
	a := conn.Close()
	b := db.Close()
	if a != nil || b != nil {
		return Storage
	}
	return nil
}

type queryer interface {
	QueryContext(context.Context, string, ...any) (*sql.Rows, error)
	QueryRowContext(context.Context, string, ...any) *sql.Row
}

func readSnapshot(q queryer) (Snapshot, error) {
	var empty Snapshot
	ctx := context.Background()
	rows, e := q.QueryContext(ctx, "SELECT type,name,tbl_name,sql FROM sqlite_schema ORDER BY name")
	if e != nil {
		return empty, InvalidStore
	}
	count := 0
	for rows.Next() {
		var kind, name, table, definition string
		if rows.Scan(&kind, &name, &table, &definition) != nil || kind != "table" || name != "inventory" || table != "inventory" || definition != physicalSchema {
			rows.Close()
			return empty, InvalidStore
		}
		count++
	}
	e = rows.Err()
	closeErr := rows.Close()
	if e != nil || closeErr != nil || count != 1 {
		return empty, InvalidStore
	}
	rows, e = q.QueryContext(ctx, "PRAGMA integrity_check")
	if e != nil {
		return empty, InvalidStore
	}
	count = 0
	for rows.Next() {
		var result string
		if rows.Scan(&result) != nil || result != "ok" {
			rows.Close()
			return empty, InvalidStore
		}
		count++
	}
	e = rows.Err()
	closeErr = rows.Close()
	if e != nil || closeErr != nil || count != 1 {
		return empty, InvalidStore
	}
	rows, e = q.QueryContext(ctx, "SELECT singleton,schema_version,generation,snapshot,typeof(singleton),typeof(schema_version),typeof(generation),typeof(snapshot) FROM inventory")
	if e != nil {
		return empty, InvalidStore
	}
	defer rows.Close()
	if !rows.Next() {
		return empty, InvalidStore
	}
	var singleton, version, generation int64
	var blob []byte
	var ti, tv, tg, tb string
	if rows.Scan(&singleton, &version, &generation, &blob, &ti, &tv, &tg, &tb) != nil || singleton != 1 || version != 1 || ti != "integer" || tv != "integer" || tg != "integer" || tb != "blob" || len(blob) > MaxSnapshot {
		return empty, InvalidStore
	}
	s, e := decodeSnapshot(blob)
	if e != nil || s.Generation != generation || rows.Next() || rows.Err() != nil {
		return empty, InvalidStore
	}
	if rows.Close() != nil {
		return empty, InvalidStore
	}
	return s, nil
}
func (s *heldState) read() (Snapshot, error) {
	db, conn, e := s.connect(false)
	if e != nil {
		return Snapshot{}, e
	}
	snapshot, e := readSnapshot(conn)
	closed := closeConnection(db, conn)
	if e != nil {
		return Snapshot{}, e
	}
	if closed != nil {
		return Snapshot{}, closed
	}
	return snapshot, nil
}
func List(path string) (snapshot Snapshot, err error) {
	s, e := acquire(path)
	if e != nil {
		return snapshot, e
	}
	defer func() {
		if e := s.close(); err == nil && e != nil {
			err = e
		}
	}()
	return s.read()
}
func configureWriter(conn *sql.Conn) error {
	ctx := context.Background()
	var journal string
	var sync, full int
	if conn.QueryRowContext(ctx, "PRAGMA journal_mode=DELETE").Scan(&journal) != nil || journal != "delete" {
		return Storage
	}
	if _, e := conn.ExecContext(ctx, "PRAGMA synchronous=EXTRA"); e != nil {
		return Storage
	}
	if _, e := conn.ExecContext(ctx, "PRAGMA fullfsync=ON"); e != nil {
		return Storage
	}
	if conn.QueryRowContext(ctx, "PRAGMA journal_mode").Scan(&journal) != nil || journal != "delete" || conn.QueryRowContext(ctx, "PRAGMA synchronous").Scan(&sync) != nil || sync != 3 || conn.QueryRowContext(ctx, "PRAGMA fullfsync").Scan(&full) != nil || full != 1 {
		return Storage
	}
	return nil
}

// A COMMIT attempt, connection close, or subsequent output can leave the caller uncertain.
func writeSnapshot(s *heldState, initial bool, action, id string, target Target, expected int64) (snapshot Snapshot, err error) {
	db, conn, e := s.connect(true)
	if e != nil {
		return snapshot, e
	}
	ctx := context.Background()
	began, wrote, attempted, committed := false, false, false, false
	defer func() {
		if began && !committed {
			_, rollbackErr := conn.ExecContext(ctx, "ROLLBACK")
			if s.faults != nil && s.faults.rollback {
				rollbackErr = Storage
			}
			if rollbackErr != nil {
				if wrote || attempted {
					err = CommitUnknown
				} else {
					err = Recovery
				}
			}
		}
		closed := closeConnection(db, conn)
		if s.faults != nil && s.faults.close {
			closed = Storage
		}
		if attempted && (err != nil || closed != nil) {
			err = CommitUnknown
		} else if closed != nil {
			if wrote {
				err = CommitUnknown
			} else if err == nil {
				err = Storage
			}
		}
	}()
	if e = configureWriter(conn); e != nil {
		return snapshot, e
	}
	if _, e = conn.ExecContext(ctx, "BEGIN IMMEDIATE"); e != nil {
		return snapshot, Storage
	}
	began = true
	if initial {
		snapshot = Snapshot{SchemaVersion: 1, Targets: []Target{}}
		wrote = true
		if _, e = conn.ExecContext(ctx, physicalSchema); e != nil {
			return snapshot, Storage
		}
	} else {
		snapshot, e = readSnapshot(conn)
		if e != nil {
			return snapshot, e
		}
		snapshot, e = change(snapshot, action, id, target, expected)
		if e != nil {
			return snapshot, e
		}
	}
	blob, e := snapshot.Canonical()
	if e != nil {
		return snapshot, e
	}
	wrote = true
	if initial {
		_, e = conn.ExecContext(ctx, "INSERT INTO inventory(singleton,schema_version,generation,snapshot) VALUES(1,1,0,?)", blob)
	} else {
		var result sql.Result
		result, e = conn.ExecContext(ctx, "UPDATE inventory SET generation=?,snapshot=? WHERE singleton=1 AND generation=?", snapshot.Generation, blob, expected)
		if e == nil {
			var n int64
			n, e = result.RowsAffected()
			if e == nil && n != 1 {
				return snapshot, Conflict
			}
		}
	}
	if e != nil {
		return snapshot, Storage
	}
	if s.faults != nil && s.faults.beforeCommit {
		return snapshot, Storage
	}
	attempted = true
	_, e = conn.ExecContext(ctx, "COMMIT")
	committed = e == nil
	if e != nil || s.faults != nil && s.faults.commit {
		return snapshot, CommitUnknown
	}
	return snapshot, nil
}
func Init(path string) (snapshot Snapshot, err error) {
	if !supported() {
		return snapshot, Unsupported
	}
	if e := checkPath(path); e != nil {
		return snapshot, e
	}
	if _, e := os.Lstat(path); !os.IsNotExist(e) {
		return snapshot, Refused
	}
	if os.Mkdir(path, 0700) != nil {
		return snapshot, Storage
	}
	for _, name := range []string{"inventory.lock", "inventory.db"} {
		f, e := os.OpenFile(filepath.Join(path, name), os.O_RDWR|os.O_CREATE|os.O_EXCL, 0600)
		if e != nil {
			return snapshot, Storage
		}
		if f.Close() != nil {
			return snapshot, Storage
		}
	}
	s, e := acquire(path)
	if e != nil {
		return snapshot, e
	}
	committed := false
	defer func() {
		if e := s.close(); err == nil && e != nil {
			if committed {
				err = CommitUnknown
			} else {
				err = e
			}
		}
	}()
	s.initial = true
	snapshot, err = writeSnapshot(s, true, "", "", Target{}, 0)
	committed = err == nil
	return snapshot, err
}
func Mutate(path, action, id string, target Target, expected int64) (snapshot Snapshot, err error) {
	if action != "add" && action != "update" && action != "remove" || !ValidID(id) || expected < 0 || expected > MaxGeneration {
		return snapshot, Invalid
	}
	if action != "remove" && (target.Validate() != nil || target.ID != id) {
		return snapshot, Invalid
	}
	s, e := acquire(path)
	if e != nil {
		return snapshot, e
	}
	committed := false
	defer func() {
		if e := s.close(); err == nil && e != nil {
			if committed {
				err = CommitUnknown
			} else {
				err = e
			}
		}
	}()
	// Diagnose with a closed read-only connection before any RW open.
	if _, e = s.read(); e != nil {
		return snapshot, e
	}
	snapshot, err = writeSnapshot(s, false, action, id, target, expected)
	committed = err == nil
	return snapshot, err
}
