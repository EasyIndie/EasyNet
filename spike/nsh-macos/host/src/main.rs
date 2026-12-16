//! Minimal EasyNet macOS host spike:
//! - Rust host using `nsh-platform-macos` `AppView` to load a TSX bundle
//! - Host <-> TSX bridge (`vpn.status` / `vpn.start` / `vpn.stop` + events)
//! - Host <-> privileged tunnel helper over a Unix socket; the helper validates
//!   the config and runs real `sing-box`. `--mode proxy` works unprivileged;
//!   `--mode tun` requires the helper daemon to run as root (launchd install).

use std::{
    env,
    fs,
    io::{BufRead, BufReader, Read, Write},
    net::TcpStream,
    os::unix::net::UnixStream,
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
const SYSTEM_SOCKET: &str = "/var/run/easynet-helper.sock";

struct Args {
    mode: String,
    config: PathBuf,
    helper: PathBuf,
    sing_box: PathBuf,
    socket: PathBuf,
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
        let default_socket = if PathBuf::from(SYSTEM_SOCKET).exists() {
            PathBuf::from(SYSTEM_SOCKET)
        } else {
            manifest_dir.join("../dev-helper.sock")
        };
        let mut socket = env::var_os("EASYNET_HELPER_SOCKET")
            .map(PathBuf::from)
            .unwrap_or(default_socket);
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
                "--socket" => socket = it.next().map(PathBuf::from).unwrap_or(socket),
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
            socket,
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
    socket: PathBuf,
    helper_log: PathBuf,
    status: String,
    detail: String,
    helper_child: Option<Child>,
}

impl Tunnel {
    fn new(args: &Args) -> Self {
        let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        Self {
            mode: args.mode.clone(),
            config: args.config.clone(),
            helper: args.helper.clone(),
            sing_box: args.sing_box.clone(),
            socket: args.socket.clone(),
            helper_log: manifest_dir.join("../vpn-helper.log"),
            status: "disconnected".into(),
            detail: String::new(),
            helper_child: None,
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

    fn request(&self, request: &Value) -> Result<Value, String> {
        let mut stream = UnixStream::connect(&self.socket)
            .map_err(|e| format!("connect helper socket {}: {e}", self.socket.display()))?;
        stream
            .set_read_timeout(Some(Duration::from_secs(10)))
            .ok();
        stream
            .set_write_timeout(Some(Duration::from_secs(5)))
            .ok();
        let mut bytes = serde_json::to_vec(request).map_err(|e| e.to_string())?;
        bytes.push(b'\n');
        stream
            .write_all(&bytes)
            .map_err(|e| format!("write helper request: {e}"))?;
        let mut reader = BufReader::new(stream);
        let mut line = String::new();
        reader
            .read_line(&mut line)
            .map_err(|e| format!("read helper response: {e}"))?;
        if line.trim().is_empty() {
            return Err("helper closed the connection without a response".into());
        }
        serde_json::from_str(line.trim()).map_err(|e| format!("invalid helper response: {e}"))
    }

    fn ensure_helper(&mut self) -> Result<(), String> {
        if self.request(&json!({"action": "status"})).is_ok() {
            return Ok(());
        }
        if self.socket == PathBuf::from(SYSTEM_SOCKET) {
            return Err(format!(
                "privileged helper socket {} is not available; install/launch the helper with sudo",
                self.socket.display()
            ));
        }
        let _ = fs::write(&self.helper_log, b"");
        let log = fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.helper_log)
            .map_err(|e| format!("open helper log: {e}"))?;
        let log_err = log.try_clone().map_err(|e| e.to_string())?;
        let child = Command::new(&self.helper)
            .arg("serve")
            .arg("--socket")
            .arg(&self.socket)
            .arg("--sing-box")
            .arg(&self.sing_box)
            .arg("--log")
            .arg(&self.helper_log)
            .stdin(Stdio::null())
            .stdout(Stdio::from(log))
            .stderr(Stdio::from(log_err))
            .spawn()
            .map_err(|e| format!("spawn helper daemon failed: {e}"))?;
        self.helper_child = Some(child);
        for _ in 0..40 {
            thread::sleep(Duration::from_millis(50));
            if self.request(&json!({"action": "status"})).is_ok() {
                return Ok(());
            }
        }
        Err("helper daemon did not start listening".into())
    }

    fn apply_response(&mut self, response: Value) {
        if let Some(status) = response.get("status").and_then(Value::as_str) {
            self.status = status.to_string();
        }
        if let Some(detail) = response.get("detail").and_then(Value::as_str) {
            self.detail = detail.to_string();
        }
    }

    fn refresh(&mut self) {
        match self.request(&json!({"action": "status"})) {
            Ok(response) => self.apply_response(response),
            Err(_) => {}
        }
    }

    fn start(&mut self) -> Value {
        if let Err(err) = self.ensure_helper() {
            self.status = "error".into();
            self.detail = err;
            return self.payload();
        }
        let config = match fs::read_to_string(&self.config) {
            Ok(config) => config,
            Err(e) => {
                self.status = "error".into();
                self.detail = format!("read config {}: {e}", self.config.display());
                return self.payload();
            }
        };
        match self.request(&json!({
            "action": "start",
            "config": config,
            "mode": self.mode,
        })) {
            Ok(response) => self.apply_response(response),
            Err(err) => {
                self.status = "error".into();
                self.detail = err;
            }
        }
        self.payload()
    }

    fn stop(&mut self) -> Value {
        if let Ok(response) = self.request(&json!({"action": "stop"})) {
            self.apply_response(response);
        } else {
            self.status = "disconnected".into();
            self.detail.clear();
        }
        self.payload()
    }

    fn shutdown_helper(&mut self) {
        let _ = self.request(&json!({"action": "shutdown"}));
        if let Some(mut child) = self.helper_child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

impl Drop for Tunnel {
    fn drop(&mut self) {
        self.shutdown_helper();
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
        host.handle("bridge.event", move |call| {
            eprintln!("[host] bridge.event: {}", call.data());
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
        "[host] starting: mode={} config={} helper={} socket={} selftest={}",
        args.mode,
        args.config.display(),
        args.helper.display(),
        args.socket.display(),
        args.selftest
    );
    let code = run_app(AppSource::Bundle(bundle), options);
    {
        let mut guard = tunnel.lock().unwrap_or_else(|e| e.into_inner());
        guard.shutdown_helper();
    }
    code
}
