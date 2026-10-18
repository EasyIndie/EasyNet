package privatepath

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
 if (directory == 2 ? !S_ISSOCK(st.st_mode) : (directory ? !S_ISDIR(st.st_mode) : !S_ISREG(st.st_mode))) return -1;
 if (ancestor) {
  if (st.st_uid != 0 && st.st_uid != getuid()) return -1;
  if (st.st_mode & 0022) {
   if (st.st_uid != 0 || !(st.st_mode & S_ISVTX) || !(st.st_mode & 0002)) return -1;
  }
 } else {
  if (st.st_uid != getuid() || (st.st_mode & 07777) != (directory == 2 ? (st.st_mode & 0700) : (directory ? 0700 : 0600))) return -1;
  if (!directory && st.st_nlink != 1) return -1;
 }
 return private_acl(path, ancestor);
}
#else
static int owned(const char *path, int ancestor, int directory) { return -1; }
#endif
*/
import "C"

import (
	"errors"
	"path/filepath"
	"strings"
	"unsafe"
)

const (
	File = iota
	Directory
	Socket
)

var Unsafe = errors.New("unsafe-private-path")

func CheckObject(path string, ancestor bool, kind int) error {
	c := C.CString(path)
	defer C.free(unsafe.Pointer(c))
	a := 0
	if ancestor {
		a = 1
	}
	if C.owned(c, C.int(a), C.int(kind)) != 0 {
		return Unsafe
	}
	return nil
}
func CheckPath(path string) error {
	if path == "" || !filepath.IsAbs(path) || filepath.Clean(path) != path || strings.ContainsRune(path, 0) || path == string(filepath.Separator) {
		return Unsafe
	}
	for p := filepath.Dir(path); ; p = filepath.Dir(p) {
		if e := CheckObject(p, true, Directory); e != nil {
			return e
		}
		if p == filepath.Dir(p) {
			break
		}
	}
	return nil
}
