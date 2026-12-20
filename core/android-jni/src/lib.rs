//! Android JNI bridge for the shared EasyNet mobile bridge.
//!
//! Exposes one JSON-in/JSON-out entry point:
//! `CoreBridge.nativeCall(method, argsJson, stateDir)` -> `{"ok":...}`.

use jni::JNIEnv;
use jni::objects::{JByteArray, JClass, JString};
use jni::sys::{jboolean, jstring};

fn guarded_call<F: FnOnce() -> String>(f: F) -> String {
    const PANIC_RESPONSE: &str = r#"{"ok":false,"error":"internal error"}"#;
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)) {
        Ok(value) => value,
        Err(_) => PANIC_RESPONSE.to_string(),
    }
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_easynet_android_CoreBridge_nativeCall(
    mut env: JNIEnv,
    _class: JClass,
    method: JString,
    args: JString,
    state_dir: JString,
) -> jstring {
    let body = guarded_call(|| {
        let method: String = env
            .get_string(&method)
            .map(|s| s.into())
            .unwrap_or_default();
        let args: String = env
            .get_string(&args)
            .map(|s| s.into())
            .unwrap_or_else(|_| "null".into());
        let state_dir: String = env
            .get_string(&state_dir)
            .map(|s| s.into())
            .unwrap_or_default();
        easynet_mobile_bridge::call_json(&method, &args, &state_dir)
    });
    env.new_string(body)
        .map(|s| s.into_raw())
        .unwrap_or(std::ptr::null_mut())
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_easynet_android_CoreBridge_nativeSetSecretKey(
    env: JNIEnv,
    _class: JClass,
    key: JByteArray,
) -> jboolean {
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let bytes = env.convert_byte_array(&key).ok()?;
        Some(easynet_mobile_bridge::set_secret_key(&bytes))
    }));
    jboolean::from(result.ok().flatten().unwrap_or(false))
}
