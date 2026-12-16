//! Minimal privileged-helper shell for the macOS spike.
//!
//! Validates a sing-box config and then `exec`s sing-box in the same process,
//! so the host owns one PID and killing it stops the tunnel. In a shipped app
//! this binary (or an equivalent launchd helper) runs as root for TUN mode;
//! for the proxy-mode spike it runs as the normal user.
//!
//! Usage:
//!   easynet-tunnel-helper --config <path> [--sing-box <path>] [--check]

use std::{
    env,
    os::unix::process::CommandExt,
    path::PathBuf,
    process::{Command, ExitCode},
};

fn main() -> ExitCode {
    let mut config: Option<PathBuf> = None;
    let mut sing_box = env::var_os("EASYNET_SINGBOX")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/opt/homebrew/bin/sing-box"));
    let mut check_only = false;

    let mut args = env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--config" | "-c" => {
                let Some(value) = args.next() else {
                    eprintln!("helper: --config needs a path");
                    return ExitCode::from(2);
                };
                config = Some(PathBuf::from(value));
            }
            "--sing-box" => {
                let Some(value) = args.next() else {
                    eprintln!("helper: --sing-box needs a path");
                    return ExitCode::from(2);
                };
                sing_box = PathBuf::from(value);
            }
            "--check" => check_only = true,
            other => {
                eprintln!("helper: unknown argument {other}");
                return ExitCode::from(2);
            }
        }
    }

    let Some(config) = config else {
        eprintln!("helper: --config is required");
        return ExitCode::from(2);
    };
    if !config.is_file() {
        eprintln!("helper: config not found: {}", config.display());
        return ExitCode::from(2);
    }

    if check_only {
        let status = Command::new(&sing_box)
            .arg("check")
            .arg("-c")
            .arg(&config)
            .status();
        return match status {
            Ok(s) if s.success() => {
                println!("helper: sing-box check OK ({})", config.display());
                ExitCode::SUCCESS
            }
            Ok(s) => ExitCode::from(s.code().unwrap_or(1) as u8),
            Err(e) => {
                eprintln!("helper: cannot run {}: {e}", sing_box.display());
                ExitCode::from(1)
            }
        };
    }

    eprintln!(
        "helper: starting sing-box ({}) with {}",
        sing_box.display(),
        config.display()
    );
    // Replace this process with sing-box; the host's child pid stays valid.
    let err = Command::new(&sing_box)
        .arg("run")
        .arg("-c")
        .arg(&config)
        .exec();
    eprintln!("helper: exec {} failed: {err}", sing_box.display());
    ExitCode::from(1)
}
