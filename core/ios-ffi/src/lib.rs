//! iOS C ABI bridge for the shared EasyNet mobile bridge.
//!
//! Swift calls `easynet_call(method, args, state_dir)` and receives a
//! heap-allocated JSON C string that must be released with
//! `easynet_free_string`.

use std::ffi::{CStr, CString, c_char, c_void};

fn read_c_string(ptr: *const c_char) -> String {
    if ptr.is_null() {
        return String::new();
    }
    unsafe { CStr::from_ptr(ptr) }
        .to_string_lossy()
        .into_owned()
}

fn into_c_string(value: String) -> *mut c_char {
    const FALLBACK: &str = r#"{"ok":false,"error":"response contained NUL"}"#;
    CString::new(value)
        .unwrap_or_else(|_| CString::new(FALLBACK).expect("fallback JSON has no NUL"))
        .into_raw()
}

fn guarded_json<F: FnOnce() -> String>(f: F) -> String {
    const PANIC_RESPONSE: &str = r#"{"ok":false,"error":"internal error"}"#;
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)) {
        Ok(value) => value,
        Err(_) => PANIC_RESPONSE.to_string(),
    }
}

/// Calls the shared mobile bridge. The returned pointer must be freed with
/// `easynet_free_string`. Panics never cross the C ABI boundary.
#[unsafe(no_mangle)]
pub extern "C" fn easynet_call(
    method: *const c_char,
    args: *const c_char,
    state_dir: *const c_char,
) -> *mut c_char {
    let body = guarded_json(|| {
        let method = read_c_string(method);
        let args = if args.is_null() {
            "null".to_string()
        } else {
            read_c_string(args)
        };
        let state_dir = read_c_string(state_dir);
        easynet_mobile_bridge::call_json(&method, &args, &state_dir)
    });
    into_c_string(body)
}

/// Calls the shared mobile bridge with a streaming event callback.
#[allow(clippy::not_unsafe_ptr_arg_deref)]
#[unsafe(no_mangle)]
pub extern "C" fn easynet_call_with_events(
    method: *const c_char,
    args: *const c_char,
    state_dir: *const c_char,
    callback: Option<extern "C" fn(*const c_char, *mut c_void)>,
    context: *mut c_void,
) -> *mut c_char {
    let body = guarded_json(|| {
        let method = read_c_string(method);
        let args = if args.is_null() {
            "null".to_string()
        } else {
            read_c_string(args)
        };
        let state_dir = read_c_string(state_dir);
        let context_addr = context as usize;
        let mut on_event = move |chunk: &str| {
            if let Some(callback) = callback
                && let Ok(text) = CString::new(chunk)
            {
                callback(text.as_ptr(), context_addr as *mut c_void);
            }
        };
        easynet_mobile_bridge::call_json_with_events(&method, &args, &state_dir, &mut on_event)
    });
    into_c_string(body)
}

/// Installs the 32-byte platform master key for encrypted local secrets.
/// Never panics across the C ABI.
#[allow(clippy::not_unsafe_ptr_arg_deref)]
#[unsafe(no_mangle)]
pub extern "C" fn easynet_set_secret_key(key: *const u8, len: usize) -> i32 {
    if key.is_null() || len != 32 {
        return 0;
    }
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let slice = unsafe { std::slice::from_raw_parts(key, len) };
        easynet_mobile_bridge::set_secret_key(slice)
    }));
    i32::from(result.unwrap_or(false))
}

/// Frees a string previously returned by `easynet_call`.
#[allow(clippy::not_unsafe_ptr_arg_deref)]
#[unsafe(no_mangle)]
pub extern "C" fn easynet_free_string(ptr: *mut c_char) {
    if !ptr.is_null() {
        unsafe {
            drop(CString::from_raw(ptr));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn c_abi_round_trip_unknown_method() {
        let method = CString::new("nope").unwrap();
        let args = CString::new("{}").unwrap();
        let state = CString::new("/tmp/easynet-ios-ffi-test").unwrap();
        let ptr = easynet_call(method.as_ptr(), args.as_ptr(), state.as_ptr());
        assert!(!ptr.is_null());
        let response = unsafe { CStr::from_ptr(ptr) }
            .to_string_lossy()
            .into_owned();
        easynet_free_string(ptr);
        let value: serde_json::Value = serde_json::from_str(&response).unwrap();
        assert_eq!(value["ok"], false);
        assert!(value["error"].as_str().unwrap().contains("unknown method"));
    }

    #[test]
    fn panics_become_error_json() {
        let response = guarded_json(|| panic!("boom"));
        let value: serde_json::Value = serde_json::from_str(&response).unwrap();
        assert_eq!(value["ok"], false);
        assert_eq!(value["error"], "internal error");
    }

    #[test]
    fn invalid_secret_key_lengths_are_rejected() {
        let short = [0u8; 31];
        assert_eq!(easynet_set_secret_key(short.as_ptr(), short.len()), 0);
        assert_eq!(easynet_set_secret_key(std::ptr::null(), 32), 0);
        let good = [7u8; 32];
        // Valid key installs for this process; no further file operations needed.
        assert_eq!(easynet_set_secret_key(good.as_ptr(), good.len()), 1);
    }

    #[test]
    fn null_pointers_are_handled() {
        let ptr = easynet_call(std::ptr::null(), std::ptr::null(), std::ptr::null());
        assert!(!ptr.is_null());
        let response = unsafe { CStr::from_ptr(ptr) }
            .to_string_lossy()
            .into_owned();
        easynet_free_string(ptr);
        let value: serde_json::Value = serde_json::from_str(&response).unwrap();
        assert_eq!(value["ok"], false);
    }

    #[test]
    fn call_with_events_abi_returns_json() {
        let method = CString::new("dns.oauth_begin").unwrap();
        let args = CString::new(r#"{"label":"ABI Test"}"#).unwrap();
        let state = CString::new("/tmp/easynet-ios-ffi-events-test").unwrap();
        let ptr = easynet_call_with_events(
            method.as_ptr(),
            args.as_ptr(),
            state.as_ptr(),
            None,
            std::ptr::null_mut(),
        );
        assert!(!ptr.is_null());
        let response = unsafe { CStr::from_ptr(ptr) }
            .to_string_lossy()
            .into_owned();
        easynet_free_string(ptr);
        let value: serde_json::Value = serde_json::from_str(&response).unwrap();
        assert_eq!(value["ok"], true, "{value}");
        assert!(
            value["result"]["auth_url"]
                .as_str()
                .unwrap()
                .contains("dash.cloudflare.com/oauth2/auth")
        );
        // Clean up the pending in-memory flow so it cannot leak into other tests.
        let complete = CString::new("dns.oauth_complete").unwrap();
        let bad = CString::new(
            r#"{"callback_url":"http://127.0.0.1:52731/oauth/cloudflare?code=x&state=wrong"}"#,
        )
        .unwrap();
        let ptr = easynet_call(complete.as_ptr(), bad.as_ptr(), state.as_ptr());
        easynet_free_string(ptr);
    }
}
