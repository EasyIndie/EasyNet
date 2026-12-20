use std::env;
use std::path::PathBuf;
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=ne_bridge.m");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("macos") {
        return;
    }
    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR"));
    let arch = match env::var("CARGO_CFG_TARGET_ARCH").as_deref() {
        Ok("aarch64") => "arm64",
        Ok("x86_64") => "x86_64",
        other => panic!("unsupported macOS architecture: {other:?}"),
    };
    let object = out_dir.join("ne_bridge.o");
    let archive = out_dir.join("libeasynet_ne_bridge.a");
    let status = Command::new("/usr/bin/xcrun")
        .args([
            "--sdk",
            "macosx",
            "clang",
            "-fobjc-arc",
            "-fblocks",
            "-O2",
            "-arch",
            arch,
            "-mmacosx-version-min=14.0",
            "-c",
            "ne_bridge.m",
            "-o",
        ])
        .arg(&object)
        .status()
        .expect("failed to run clang for ne_bridge.m");
    assert!(status.success(), "clang failed compiling ne_bridge.m");
    let _ = std::fs::remove_file(&archive);
    let status = Command::new("/usr/bin/ar")
        .arg("rcs")
        .arg(&archive)
        .arg(&object)
        .status()
        .expect("failed to run ar");
    assert!(
        status.success(),
        "ar failed creating libeasynet_ne_bridge.a"
    );
    println!("cargo:rustc-link-search=native={}", out_dir.display());
    println!("cargo:rustc-link-lib=static=easynet_ne_bridge");
    println!("cargo:rustc-link-lib=framework=Foundation");
    println!("cargo:rustc-link-lib=framework=NetworkExtension");
    println!("cargo:rustc-link-lib=framework=SystemExtensions");
}
