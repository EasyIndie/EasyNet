//! Checks that local state paths and objects are private to the current user.
//!
//! This mirrors the Go `internal/privatepath` guard: no symlinks, owner and
//! mode checks, single-link files, and (on macOS) an ACL that grants nothing
//! to other users and no write access on ancestors.

use std::ffi::CString;
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    File = 0,
    Directory = 1,
    #[allow(dead_code)]
    Socket = 2,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UnsafePrivatePath;

pub(crate) fn check_object(
    path: &Path,
    ancestor: bool,
    kind: Kind,
) -> Result<(), UnsafePrivatePath> {
    let s = path.to_str().ok_or(UnsafePrivatePath)?;
    if s.contains('\0') {
        return Err(UnsafePrivatePath);
    }
    let c = CString::new(s).map_err(|_| UnsafePrivatePath)?;
    let result = imp::owned(&c, ancestor, kind);
    if result == 0 {
        Ok(())
    } else {
        Err(UnsafePrivatePath)
    }
}

pub(crate) fn check_path(path: &Path) -> Result<(), UnsafePrivatePath> {
    let s = path.to_str().ok_or(UnsafePrivatePath)?;
    if s.is_empty() || !s.starts_with('/') || s == "/" || s.contains('\0') || s.ends_with('/') {
        return Err(UnsafePrivatePath);
    }
    let mut clean = true;
    for part in s[1..].split('/') {
        if part.is_empty() || part == "." || part == ".." {
            clean = false;
            break;
        }
    }
    if !clean {
        return Err(UnsafePrivatePath);
    }
    // Android/iOS app data directories sit under system ancestors whose modes
    // are not Unix-private (e.g. Android /data is group-writable, and iOS app
    // containers live under system-managed Library directories); the app
    // sandbox kernel enforces the isolation boundary, so only the state objects
    // under the app's own files directory are checked there.
    #[cfg(any(target_os = "android", target_os = "ios"))]
    return Ok(());
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    {
        let mut current = path.parent();
        while let Some(p) = current {
            check_object(p, true, Kind::Directory)?;
            match p.parent() {
                Some(parent) if parent != p => current = Some(parent),
                _ => break,
            }
        }
        Ok(())
    }
}

#[cfg(target_os = "macos")]
mod imp {
    use super::Kind;
    use std::ffi::{CStr, c_char, c_int, c_void};

    const FILESEC_ACL: c_int = 5;
    const ACL_FIRST_ENTRY: c_int = 0;
    const ACL_NEXT_ENTRY: c_int = -1;
    const ACL_EXTENDED_ALLOW: c_int = 1;
    const ACL_EXTENDED_DENY: c_int = 2;

    const READ_BITS: u64 = (1 << 1) | (1 << 3) | (1 << 7) | (1 << 9) | (1 << 11) | (1 << 20);
    const WRITE_BITS: u64 =
        (1 << 2) | (1 << 4) | (1 << 5) | (1 << 6) | (1 << 8) | (1 << 10) | (1 << 12) | (1 << 13);

    #[link(name = "System")]
    unsafe extern "C" {
        fn filesec_init() -> *mut c_void;
        fn filesec_free(security: *mut c_void);
        #[cfg_attr(target_arch = "x86_64", link_name = "lstatx_np$INODE64")]
        fn lstatx_np(
            path: *const c_char,
            metadata: *mut libc::stat,
            security: *mut c_void,
        ) -> c_int;
        fn filesec_query_property(
            security: *mut c_void,
            property: c_int,
            present: *mut c_int,
        ) -> c_int;
        fn filesec_get_property(
            security: *mut c_void,
            property: c_int,
            acl: *mut *mut c_void,
        ) -> c_int;
        fn acl_valid(acl: *mut c_void) -> c_int;
        fn acl_get_entry(acl: *mut c_void, entry_id: c_int, entry: *mut *mut c_void) -> c_int;
        fn acl_get_tag_type(entry: *mut c_void, tag: *mut c_int) -> c_int;
        fn acl_get_permset_mask_np(entry: *mut c_void, mask: *mut u64) -> c_int;
        fn acl_free(obj: *mut c_void) -> c_int;
    }

    fn private_acl(path: &CStr, ancestor: bool) -> bool {
        unsafe {
            let security = filesec_init();
            if security.is_null() {
                return false;
            }
            let mut metadata: libc::stat = std::mem::zeroed();
            let mut present: c_int = 0;
            let stat_ok = lstatx_np(path.as_ptr(), &mut metadata, security) == 0;
            let query_ok =
                stat_ok && filesec_query_property(security, FILESEC_ACL, &mut present) == 0;
            if !query_ok {
                filesec_free(security);
                return false;
            }
            if present == 0 {
                filesec_free(security);
                return true;
            }
            let mut acl: *mut c_void = std::ptr::null_mut();
            let result = filesec_get_property(security, FILESEC_ACL, &mut acl);
            filesec_free(security);
            if result != 0 || acl.is_null() {
                return false;
            }
            if acl_valid(acl) != 0 {
                acl_free(acl);
                return false;
            }
            let mut index = ACL_FIRST_ENTRY;
            loop {
                let mut entry: *mut c_void = std::ptr::null_mut();
                if acl_get_entry(acl, index, &mut entry) != 0 {
                    let ok = std::io::Error::last_os_error().raw_os_error() == Some(libc::EINVAL);
                    acl_free(acl);
                    return ok;
                }
                index = ACL_NEXT_ENTRY;
                let mut tag: c_int = 0;
                if acl_get_tag_type(entry, &mut tag) != 0 {
                    acl_free(acl);
                    return false;
                }
                let mut mask: u64 = 0;
                if acl_get_permset_mask_np(entry, &mut mask) != 0
                    || (mask & !(READ_BITS | WRITE_BITS)) != 0
                {
                    acl_free(acl);
                    return false;
                }
                if tag == ACL_EXTENDED_DENY {
                    continue;
                }
                if tag != ACL_EXTENDED_ALLOW || !ancestor || (mask & WRITE_BITS) != 0 {
                    acl_free(acl);
                    return false;
                }
            }
        }
    }

    pub(super) fn owned(path: &CStr, ancestor: bool, kind: Kind) -> c_int {
        unsafe {
            let security = filesec_init();
            if security.is_null() {
                return -1;
            }
            let mut st: libc::stat = std::mem::zeroed();
            if lstatx_np(path.as_ptr(), &mut st, security) != 0 {
                filesec_free(security);
                return -1;
            }
            // Query the ACL with the metadata read above.
            let mut present: c_int = 0;
            let query_ok = filesec_query_property(security, FILESEC_ACL, &mut present) == 0;
            filesec_free(security);
            if !query_ok {
                return -1;
            }
            let mode = st.st_mode as u32;
            let file_type = mode & u32::from(libc::S_IFMT);
            if file_type == u32::from(libc::S_IFLNK) {
                return -1;
            }
            let type_ok = match kind {
                Kind::Socket => file_type == u32::from(libc::S_IFSOCK),
                Kind::Directory => file_type == u32::from(libc::S_IFDIR),
                Kind::File => file_type == u32::from(libc::S_IFREG),
            };
            if !type_ok {
                return -1;
            }
            let uid = st.st_uid;
            if ancestor {
                if uid != 0 && uid != libc::getuid() {
                    return -1;
                }
                if (mode & 0o022) != 0 && !(uid == 0 && (mode & 0o1000) != 0 && (mode & 0o002) != 0)
                {
                    return -1;
                }
            } else {
                if uid != libc::getuid() {
                    return -1;
                }
                let expected = match kind {
                    Kind::Socket => mode & 0o700,
                    Kind::Directory => 0o700,
                    Kind::File => 0o600,
                };
                if (mode & 0o7777) != expected {
                    return -1;
                }
                if !matches!(kind, Kind::Directory | Kind::Socket) && st.st_nlink != 1 {
                    return -1;
                }
            }
            if !private_acl(path, ancestor) {
                return -1;
            }
            0
        }
    }
}

#[cfg(not(target_os = "macos"))]
mod imp {
    use super::Kind;
    use std::ffi::CStr;

    // libc file-type constants are u32 on Linux and u16 on macOS; keep the
    // explicit conversion portable across both targets.
    #[allow(clippy::unnecessary_cast, clippy::useless_conversion)]
    pub(super) fn owned(path: &CStr, ancestor: bool, kind: Kind) -> i32 {
        unsafe {
            let mut st: libc::stat = std::mem::zeroed();
            if libc::lstat(path.as_ptr(), &mut st) != 0 {
                return -1;
            }
            let mode = st.st_mode as u32;
            let file_type = mode & u32::from(libc::S_IFMT);
            if file_type == u32::from(libc::S_IFLNK) {
                return -1;
            }
            let type_ok = match kind {
                Kind::Socket => file_type == u32::from(libc::S_IFSOCK),
                Kind::Directory => file_type == u32::from(libc::S_IFDIR),
                Kind::File => file_type == u32::from(libc::S_IFREG),
            };
            if !type_ok {
                return -1;
            }
            let uid = st.st_uid;
            if ancestor {
                if uid != 0 && uid != libc::getuid() {
                    return -1;
                }
                if (mode & 0o022) != 0 && !(uid == 0 && (mode & 0o1000) != 0 && (mode & 0o002) != 0)
                {
                    return -1;
                }
            } else {
                if uid != libc::getuid() {
                    return -1;
                }
                let expected = match kind {
                    Kind::Socket => mode & 0o700,
                    Kind::Directory => 0o700,
                    Kind::File => 0o600,
                };
                if (mode & 0o7777) != expected {
                    return -1;
                }
                if !matches!(kind, Kind::Directory | Kind::Socket) && st.st_nlink != 1 {
                    return -1;
                }
            }
            0
        }
    }
}
