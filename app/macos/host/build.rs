use std::env;
use std::path::PathBuf;
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=ne_bridge.m");
    println!("cargo:rerun-if-changed=menubar.m");
    println!("cargo:rerun-if-changed=oauth_ui.m");
    println!("cargo:rerun-if-changed=qr_ui.m");
    println!("cargo:rerun-if-changed=../../shared/apple/cloudflare_oauth_policy.h");
    println!("cargo:rerun-if-changed=../../shared/apple/cloudflare_oauth_policy.m");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("macos") {
        return;
    }
    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR"));
    let arch = match env::var("CARGO_CFG_TARGET_ARCH").as_deref() {
        Ok("aarch64") => "arm64",
        Ok("x86_64") => "x86_64",
        other => panic!("unsupported macOS architecture: {other:?}"),
    };
    let archive = out_dir.join("libeasynet_ne_bridge.a");
    let _ = std::fs::remove_file(&archive);
    let sources: [(&str, &str); 5] = [
        ("ne_bridge.m", "ne_bridge.o"),
        ("menubar.m", "menubar.o"),
        ("oauth_ui.m", "oauth_ui.o"),
        ("qr_ui.m", "qr_ui.o"),
        (
            "../../shared/apple/cloudflare_oauth_policy.m",
            "cloudflare_oauth_policy.o",
        ),
    ];
    for (source, object_name) in sources {
        let object = out_dir.join(object_name);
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
                "-I",
                "../../shared/apple",
                "-c",
                source,
                "-o",
            ])
            .arg(&object)
            .status()
            .unwrap_or_else(|error| panic!("failed to run clang for {source}: {error}"));
        assert!(status.success(), "clang failed compiling {source}");
        let status = Command::new("/usr/bin/ar")
            .arg("rcs")
            .arg(&archive)
            .arg(&object)
            .status()
            .expect("failed to run ar");
        assert!(
            status.success(),
            "ar failed adding {source} to libeasynet_ne_bridge.a"
        );
    }
    println!("cargo:rustc-link-search=native={}", out_dir.display());
    println!("cargo:rustc-link-lib=static=easynet_ne_bridge");
    println!("cargo:rustc-link-lib=framework=Foundation");
    println!("cargo:rustc-link-lib=framework=NetworkExtension");
    println!("cargo:rustc-link-lib=framework=SystemExtensions");
    println!("cargo:rustc-link-lib=framework=AppKit");
    println!("cargo:rustc-link-lib=framework=WebKit");
    println!("cargo:rustc-link-lib=framework=AVFoundation");
    println!("cargo:rustc-link-lib=framework=CoreImage");
    println!("cargo:rustc-link-lib=framework=CoreMedia");
}
