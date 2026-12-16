//! Minimal EasyNet macOS host spike:
//! - Rust host using `nsh-platform-macos::AppView` via `run_app` to load a TSX bundle
//! - Host <-> TSX bridge (`vpn.status` / `vpn.start` / `vpn.stop` + events)
//! - Starts/stops a real `sing-box` child through `easynet-tunnel-helper`
//!
//! `--mode proxy` (default) uses a local HTTP/SOCKS inbound (no root needed);
//! `--mode tun` uses a TUN config and expects the helper/sing-box to run with
//! the privileges TUN requires (root / a future launchd privileged helper).

use std::{
    env,
    fs::{self, OpenOptions},
    io::{Read, Write},
    net::TcpStream,
    path::PathBuf,
    process::{Child, Command, ExitCode, Stdio},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
    thread,
    time::Duration,
};

use nsh_platform_macos::{AppOptions, AppSource, AssetBase, Bundle, run_app, set_ui_sets};
use serde_json::{json, Map, Value};

const PROXY_ADDR: &str = "127.0.0.1:17890";

struct Args {
    mode: String,
    config: PathBuf,
    helper: PathBuf,
    sing_box: PathBuf,
    selftest: bool,
    http_check: Option<String>,
    background: bool,
}

impl Args {
    fn parse() -> Self {
        let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let mut mode = env::var("EASYNET_SPIKE_MODE").unwrap_or_else(|_| "proxy".into());
        let mut config = env::var_os("EASYNET_SINGBOX_CONFIG").map(PathBuf::from);
        let default_helper = env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|d| d.join("easynet-tunnel-helper")))
            .unwrap_or_else(|| PathBuf::from("easynet-tunnel-helper"));
        let mut helper = env::var_os("EASYNET_HELPER")
            .map(PathBuf::from)
            .unwrap_or(default_helper);
        let mut sing_box = env::var_os("EASYNET_SINGBOX")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("/opt/homebrew/bin/sing-box"));
        let mut selftest = false;
        let mut http_check = None;
        let mut background = false;

        let mut it = env::args().skip(1);
        while let Some(arg) = it.next() {
            match arg.as_str() {
                "--mode" => mode = it.next().unwrap_or_else(|| "proxy".into()),
                "--config" => config = it.next().map(PathBuf::from),
                "--helper" => helper = it.next().map(PathBuf::from).unwrap_or(helper),
                "--sing-box" => sing_box = it.next().map(PathBuf::from).unwrap_or(sing_box),
                "--selftest" => selftest = true,
                "--http-check" => http_check = it.next(),
                "--background" => background = true,
                other => eprintln!("[host] ignoring unknown argument {other}"),
            }
        }
        let config = config.unwrap_or_else(|| {
            manifest_dir.join("../config").join(if mode == "tun" {
                "tun.json"
            } else {
                "proxy.json"
            })
        });
        Self {
            mode,
            config,
            helper,
            sing_box,
            selftest,
            http_check,
            background,
        }
    }
}

struct Tunnel {
    mode: String,
    config: PathBuf,
    helper: PathBuf,
    sing_box: PathBuf,
    log_path: PathBuf,
    status: String,
    detail: String,
    child: Option<Child>,
}

impl Tunnel {
    fn new(args: &Args) -> Self {
        let log_path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../vpn-helper.log");
        Self {
            mode: args.mode.clone(),
            config: args.config.clone(),
            helper: args.helper.clone(),
            sing_box: args.sing_box.clone(),
            log_path,
            status: "disconnected".into(),
            detail: String::new(),
            child: None,
        }
    }

    fn payload(&self) -> Value {
        json!({
            "status": self.status,
            "host": "macos-rust",
            "mode": self.mode,
            "detail": self.detail,
        })
    }

    fn log_tail(&self) -> String {
        let text = fs::read_to_string(&self.log_path).unwrap_or_default();
        let lines: Vec<&str> = text.lines().filter(|l| !l.trim().is_empty()).collect();
        lines[lines.len().saturating_sub(3)..].join(" | ")
    }

    fn check_config(&self) -> Result<(), String> {
        let out = Command::new(&self.helper)
            .arg("--sing-box")
            .arg(&self.sing_box)
            .arg("--config")
            .arg(&self.config)
            .arg("--check")
            .output()
            .map_err(|e| format!("spawn helper --check failed: {e}"))?;
        if out.status.success() {
            Ok(())
        } else {
            let stderr = String::from_utf8_lossy(&out.stderr);
            let stdout = String::from_utf8_lossy(&out.stdout);
            Err(format!(
                "sing-box check failed ({}): {} {}",
                out.status,
                stderr.trim(),
                stdout.trim()
            ))
        }
    }

    fn refresh(&mut self) {
        let Some(child) = self.child.as_mut() else {
            return;
        };
        match child.try_wait() {
            Ok(Some(status)) => {
                self.child = None;
                self.status = "error".into();
                self.detail = format!("sing-box exited ({status}): {}", self.log_tail());
            }
            Ok(None) => {}
            Err(e) => {
                self.status = "error".into();
                self.detail = format!("wait failed: {e}");
            }
        }
    }

    fn start(&mut self) -> Value {
        self.refresh();
        if self.status == "connected" && self.child.is_some() {
            return self.payload();
        }
        if self.child.is_some() {
            self.stop_inner();
        }
        if let Err(err) = self.check_config() {
            self.status = "error".into();
            self.detail = err;
            return self.payload();
        }
        let _ = fs::write(&self.log_path, b"");
        let log = match OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.log_path)
        {
            Ok(file) => file,
            Err(e) => {
                self.status = "error".into();
                self.detail = format!("cannot open helper log: {e}");
                return self.payload();
            }
        };
        let log_err = match log.try_clone() {
            Ok(file) => file,
            Err(e) => {
                self.status = "error".into();
                self.detail = format!("cannot clone helper log: {e}");
                return self.payload();
            }
        };
        let spawn = Command::new(&self.helper)
            .arg("--sing-box")
            .arg(&self.sing_box)
            .arg("--config")
            .arg(&self.config)
            .stdin(Stdio::null())
            .stdout(Stdio::from(log))
            .stderr(Stdio::from(log_err))
            .spawn();
        match spawn {
            Ok(child) => {
                self.child = Some(child);
                self.status = "connected".into();
                self.detail = format!("mode={} config={}", self.mode, self.config.display());
                thread::sleep(Duration::from_millis(500));
                self.refresh();
                if self.status == "connected" {
                    let pid = self.child.as_ref().map(Child::id).unwrap_or(0);
                    self.detail = format!(
                        "pid={pid} mode={} config={}",
                        self.mode,
                        self.config.display()
                    );
                }
            }
            Err(e) => {
                self.status = "error".into();
                self.detail = format!("spawn helper failed: {e}");
            }
        }
        self.payload()
    }

    fn stop_inner(&mut self) {
        if let Some(mut child) = self.child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
        self.status = "disconnected".into();
        self.detail.clear();
    }

    fn stop(&mut self) -> Value {
        self.stop_inner();
        self.payload()
    }
}

impl Drop for Tunnel {
    fn drop(&mut self) {
        self.stop_inner();
    }
}

fn probe_http(target: &str) -> Result<String, String> {
    let mut stream =
        TcpStream::connect(PROXY_ADDR).map_err(|e| format!("connect {PROXY_ADDR}: {e}"))?;
    stream
        .set_read_timeout(Some(Duration::from_secs(5)))
        .map_err(|e| format!("set timeout: {e}"))?;
    write!(
        stream,
        "GET http://{target}/ HTTP/1.1\r\nHost: {target}\r\nConnection: close\r\n\r\n"
    )
    .map_err(|e| format!("write request: {e}"))?;
    let mut response = String::new();
    stream
        .read_to_string(&mut response)
        .map_err(|e| format!("read response: {e}"))?;
    let first = response.lines().next().unwrap_or("").trim().to_string();
    if first.contains(" 200 ") || first.contains(" 301 ") {
        Ok(first)
    } else {
        Err(format!("unexpected response: {first:?}"))
    }
}

fn main() -> ExitCode {
    let args = Args::parse();
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let bundle_dir = env::var_os("EASYNET_NSH_BUNDLE")
        .map(PathBuf::from)
        .unwrap_or_else(|| manifest_dir.join("../bundle"));
    let bundle_js = bundle_dir.join("bundle.js");
    let bundle = match Bundle::read(&bundle_js) {
        Ok(bundle) => bundle,
        Err(e) => {
            eprintln!("[host] cannot read bundle {}: {e}", bundle_js.display());
            return ExitCode::from(1);
        }
    };

    set_ui_sets(vec![nsh_base::registry()]);

    let tunnel = Arc::new(Mutex::new(Tunnel::new(&args)));
    let mut options = AppOptions {
        title: "EasyNet macOS Spike".into(),
        size: (560, 700),
        background: args.background || args.selftest,
        asset_base: Some(AssetBase::Directory(bundle_dir.join("assets"))),
        ..AppOptions::default()
    };
    let host = options.host.clone();
    host.set_params(Map::from_iter([
        ("host".to_string(), json!("macos-rust")),
        ("mode".to_string(), json!(args.mode)),
    ]));

    {
        let tunnel = Arc::clone(&tunnel);
        host.handle("vpn.status", move |call| {
            eprintln!("[host] vpn.status");
            let payload = {
                let mut guard = tunnel.lock().unwrap_or_else(|e| e.into_inner());
                guard.refresh();
                guard.payload()
            };
            call.resolve(payload);
        });
    }
    {
        let tunnel = Arc::clone(&tunnel);
        let events = host.clone();
        host.handle("vpn.start", move |call| {
            eprintln!("[host] vpn.start");
            let payload = {
                let mut guard = tunnel.lock().unwrap_or_else(|e| e.into_inner());
                guard.start()
            };
            eprintln!("[host] vpn.start -> {payload}");
            let _ = events.send("vpn.status", payload.clone());
            call.resolve(payload);
        });
    }
    {
        let tunnel = Arc::clone(&tunnel);
        let events = host.clone();
        host.handle("vpn.stop", move |call| {
            eprintln!("[host] vpn.stop");
            let payload = {
                let mut guard = tunnel.lock().unwrap_or_else(|e| e.into_inner());
                guard.stop()
            };
            eprintln!("[host] vpn.stop -> {payload}");
            let _ = events.send("vpn.status", payload.clone());
            call.resolve(payload);
        });
    }
    {
        let events = host.clone();
        host.handle("bridge.event", move |call| {
            eprintln!("[host] bridge.event: {}", call.data());
            let _ = &events;
            call.resolve(Value::Null);
        });
    }
    {
        let tunnel = Arc::clone(&tunnel);
        let events = host.clone();
        let selftest = args.selftest;
        let http_check = args.http_check.clone();
        let ran = Arc::new(AtomicBool::new(false));
        host.handle("bridge.ready", move |call| {
            eprintln!("[host] bridge.ready: {}", call.data());
            call.resolve(Value::Null);
            if !selftest || ran.swap(true, Ordering::SeqCst) {
                return;
            }
            let tunnel = Arc::clone(&tunnel);
            let events = events.clone();
            let http_check = http_check.clone();
            thread::spawn(move || {
                thread::sleep(Duration::from_millis(400));
                eprintln!("[selftest] starting VPN");
                let payload = {
                    let mut guard = tunnel.lock().unwrap_or_else(|e| e.into_inner());
                    guard.start()
                };
                eprintln!("[selftest] start result: {payload}");
                let _ = events.send("vpn.status", payload.clone());

                if payload["status"] == "connected" {
                    if let Some(target) = http_check {
                        let mut last_error = String::new();
                        let mut ok = false;
                        for _ in 0..12 {
                            match probe_http(&target) {
                                Ok(first_line) => {
                                    eprintln!("[selftest] proxy HTTP check OK: {first_line}");
                                    ok = true;
                                    break;
                                }
                                Err(e) => {
                                    last_error = e;
                                    thread::sleep(Duration::from_millis(250));
                                }
                            }
                        }
                        if !ok {
                            eprintln!("[selftest] proxy HTTP check FAILED: {last_error}");
                        }
                    }
                }

                thread::sleep(Duration::from_millis(600));
                let stopped = {
                    let mut guard = tunnel.lock().unwrap_or_else(|e| e.into_inner());
                    guard.stop()
                };
                eprintln!("[selftest] stop result: {stopped}");
                let _ = events.send("vpn.status", stopped);
                thread::sleep(Duration::from_millis(400));
                eprintln!("[selftest] done");
                nsh_platform_macos::quit_app();
            });
        });
    }

    options.host = host;
    eprintln!(
        "[host] starting: mode={} config={} helper={} selftest={}",
        args.mode,
        args.config.display(),
        args.helper.display(),
        args.selftest
    );
    run_app(AppSource::Bundle(bundle), options)
}
