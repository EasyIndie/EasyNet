//! Minimal EasyNet tunnel helper.
//!
//! Two modes:
//! - one-shot: `--config <path> [--sing-box <path>] [--check]`
//! - daemon:   `serve --socket <path> [--socket-uid N] [--sing-box <path>] [--log <path>]`
//!
//! The daemon accepts newline-delimited JSON requests on a Unix socket:
//!   {"action":"status"}
//!   {"action":"start","config":"<sing-box config JSON>","mode":"proxy|tun"}
//!   {"action":"stop"}
//!   {"action":"shutdown"}
//! It answers with a JSON status object. `tun` requires the daemon to run as
//! root (the installed launchd helper); proxy mode works as the current user so
//! the IPC can be tested without privileges.

use std::{
    env,
    fs::{self, OpenOptions},
    io::{BufRead, BufReader, Write},
    os::unix::{
        fs::PermissionsExt,
        net::{UnixListener, UnixStream},
        process::CommandExt,
    },
    path::{Path, PathBuf},
    process::{Child, Command, ExitCode, Stdio},
    sync::{Arc, Mutex},
    time::Duration,
};

use serde_json::{Value, json};

unsafe extern "C" {
    fn geteuid() -> u32;
    fn chown(path: *const i8, uid: u32, gid: u32) -> i32;
}

fn is_root() -> bool {
    unsafe { geteuid() == 0 }
}

struct State {
    sing_box: PathBuf,
    log_path: PathBuf,
    child: Option<Child>,
    config_path: Option<PathBuf>,
    mode: String,
    status: String,
    detail: String,
}

impl State {
    fn new(sing_box: PathBuf, log_path: PathBuf) -> Self {
        Self {
            sing_box,
            log_path,
            child: None,
            config_path: None,
            mode: "proxy".into(),
            status: "disconnected".into(),
            detail: String::new(),
        }
    }

    fn log_tail(&self) -> String {
        let text = fs::read_to_string(&self.log_path).unwrap_or_default();
        let lines: Vec<&str> = text.lines().filter(|l| !l.trim().is_empty()).collect();
        lines[lines.len().saturating_sub(4)..].join(" | ")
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

    fn payload(&self) -> Value {
        let pid = self.child.as_ref().map(Child::id).unwrap_or(0);
        json!({
            "status": self.status,
            "mode": self.mode,
            "detail": self.detail,
            "pid": pid,
            "root": is_root(),
        })
    }

    fn stop_inner(&mut self) -> Value {
        if let Some(mut child) = self.child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
        if let Some(path) = self.config_path.take() {
            let _ = fs::remove_file(path);
        }
        self.status = "disconnected".into();
        self.detail.clear();
        self.payload()
    }

    fn check_config(&self, config_path: &Path) -> Result<(), String> {
        let out = Command::new(&self.sing_box)
            .arg("check")
            .arg("-c")
            .arg(config_path)
            .output()
            .map_err(|e| format!("cannot run {}: {e}", self.sing_box.display()))?;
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

    fn start(&mut self, config_content: &str, mode: &str) -> Value {
        self.refresh();
        if self.child.is_some() && self.status == "connected" {
            return self.payload();
        }
        if self.child.is_some() {
            self.stop_inner();
        }
        self.mode = mode.to_string();
        if mode == "tun" && !is_root() {
            self.status = "error".into();
            self.detail =
                "privileged helper is not running as root; install/launch the helper with sudo"
                    .into();
            return self.payload();
        }
        if self.log_path.as_os_str().is_empty() {
            let _ = fs::write("/tmp/easynet-helper.log", b"");
        } else {
            let _ = fs::write(&self.log_path, b"");
        }
        let config_path = env::temp_dir().join(format!(
            "easynet-helper-{}-{}.json",
            std::process::id(),
            now_nanos()
        ));
        if let Err(e) = fs::write(&config_path, config_content.as_bytes()) {
            self.status = "error".into();
            self.detail = format!("cannot write temp config: {e}");
            return self.payload();
        }
        let _ = fs::set_permissions(&config_path, fs::Permissions::from_mode(0o600));
        if let Err(err) = self.check_config(&config_path) {
            let _ = fs::remove_file(&config_path);
            self.status = "error".into();
            self.detail = err;
            return self.payload();
        }
        let log_target = if self.log_path.as_os_str().is_empty() {
            PathBuf::from("/tmp/easynet-helper.log")
        } else {
            self.log_path.clone()
        };
        let log = match OpenOptions::new()
            .create(true)
            .append(true)
            .open(&log_target)
        {
            Ok(file) => file,
            Err(e) => {
                let _ = fs::remove_file(&config_path);
                self.status = "error".into();
                self.detail = format!("cannot open helper log: {e}");
                return self.payload();
            }
        };
        let log_err = match log.try_clone() {
            Ok(file) => file,
            Err(e) => {
                let _ = fs::remove_file(&config_path);
                self.status = "error".into();
                self.detail = format!("cannot clone helper log: {e}");
                return self.payload();
            }
        };
        let spawn = Command::new(&self.sing_box)
            .arg("run")
            .arg("-c")
            .arg(&config_path)
            .stdin(Stdio::null())
            .stdout(Stdio::from(log))
            .stderr(Stdio::from(log_err))
            .spawn();
        match spawn {
            Ok(child) => {
                self.child = Some(child);
                self.config_path = Some(config_path);
                self.status = "connected".into();
                self.detail = format!("mode={mode}");
                std::thread::sleep(Duration::from_millis(500));
                self.refresh();
                if self.status == "connected" {
                    self.detail = format!(
                        "pid={} mode={} root={}",
                        self.child.as_ref().map(Child::id).unwrap_or(0),
                        self.mode,
                        is_root()
                    );
                }
            }
            Err(e) => {
                let _ = fs::remove_file(&config_path);
                self.status = "error".into();
                self.detail = format!("spawn sing-box failed: {e}");
            }
        }
        self.payload()
    }
}

impl Drop for State {
    fn drop(&mut self) {
        self.stop_inner();
    }
}

fn now_nanos() -> u128 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0)
}

fn send_json(stream: &mut UnixStream, value: &Value) -> std::io::Result<()> {
    let mut bytes = serde_json::to_vec(value).unwrap_or_default();
    bytes.push(b'\n');
    stream.write_all(&bytes)
}

fn handle_request(state: &Arc<Mutex<State>>, request: &Value) -> (Value, bool) {
    let action = request
        .get("action")
        .and_then(Value::as_str)
        .unwrap_or_default();
    match action {
        "status" => {
            let mut guard = state.lock().unwrap_or_else(|e| e.into_inner());
            guard.refresh();
            (guard.payload(), false)
        }
        "start" => {
            let config = request
                .get("config")
                .and_then(Value::as_str)
                .unwrap_or_default();
            let mode = request
                .get("mode")
                .and_then(Value::as_str)
                .unwrap_or("proxy");
            let mut guard = state.lock().unwrap_or_else(|e| e.into_inner());
            if config.trim().is_empty() {
                guard.status = "error".into();
                guard.detail = "missing config".into();
                (guard.payload(), false)
            } else {
                (guard.start(config, mode), false)
            }
        }
        "stop" => {
            let mut guard = state.lock().unwrap_or_else(|e| e.into_inner());
            (guard.stop_inner(), false)
        }
        "shutdown" => {
            let mut guard = state.lock().unwrap_or_else(|e| e.into_inner());
            let payload = guard.stop_inner();
            (payload, true)
        }
        other => (
            json!({"status":"error","detail":format!("unknown action: {other}")}),
            false,
        ),
    }
}

fn serve(
    socket: PathBuf,
    socket_uid: Option<u32>,
    sing_box: PathBuf,
    log_path: PathBuf,
) -> ExitCode {
    if let Some(parent) = socket.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let _ = fs::remove_file(&socket);
    let cleanup_socket = socket.clone();
    let listener = match UnixListener::bind(&socket) {
        Ok(listener) => listener,
        Err(e) => {
            eprintln!("helper: cannot bind {}: {e}", socket.display());
            return ExitCode::from(1);
        }
    };
    let _ = fs::set_permissions(&socket, fs::Permissions::from_mode(0o600));
    if let Some(uid) = socket_uid {
        if let Ok(cpath) = std::ffi::CString::new(socket.as_os_str().as_encoded_bytes()) {
            unsafe {
                let _ = chown(cpath.as_ptr(), uid, u32::MAX);
            }
        }
    }
    eprintln!(
        "helper: listening on {} (root={}, sing-box={})",
        socket.display(),
        is_root(),
        sing_box.display()
    );
    let state = Arc::new(Mutex::new(State::new(sing_box, log_path)));
    'accept: for stream in listener.incoming() {
        let Ok(mut stream) = stream else {
            continue;
        };
        let mut line = String::new();
        let mut reader = match stream.try_clone() {
            Ok(clone) => BufReader::new(clone),
            Err(_) => continue,
        };
        if reader.read_line(&mut line).is_err() || line.trim().is_empty() {
            continue;
        }
        let request: Value = match serde_json::from_str(line.trim()) {
            Ok(value) => value,
            Err(e) => {
                let _ = send_json(
                    &mut stream,
                    &json!({"status":"error","detail":format!("invalid json: {e}")}),
                );
                continue;
            }
        };
        let (response, shutdown) = handle_request(&state, &request);
        let _ = send_json(&mut stream, &response);
        if shutdown {
            break 'accept;
        }
    }
    let _ = fs::remove_file(cleanup_socket);
    ExitCode::SUCCESS
}

fn main() -> ExitCode {
    let mut args: Vec<String> = env::args().skip(1).collect();
    if args.first().is_some_and(|a| a == "serve") {
        args.remove(0);
        let mut socket: Option<PathBuf> = None;
        let mut socket_uid: Option<u32> = None;
        let mut sing_box = default_sing_box();
        let mut log_path = PathBuf::new();
        let mut it = args.into_iter();
        while let Some(arg) = it.next() {
            match arg.as_str() {
                "--socket" => socket = it.next().map(PathBuf::from),
                "--socket-uid" => socket_uid = it.next().and_then(|v| v.parse().ok()),
                "--sing-box" => {
                    if let Some(v) = it.next() {
                        sing_box = PathBuf::from(v);
                    }
                }
                "--log" => log_path = it.next().map(PathBuf::from).unwrap_or_default(),
                other => {
                    eprintln!("helper: unknown serve argument {other}");
                    return ExitCode::from(2);
                }
            }
        }
        let Some(socket) = socket else {
            eprintln!("helper: serve requires --socket");
            return ExitCode::from(2);
        };
        return serve(socket, socket_uid, sing_box, log_path);
    }

    let mut config: Option<PathBuf> = None;
    let mut sing_box = default_sing_box();
    let mut check_only = false;
    let mut it = args.into_iter();
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "--config" | "-c" => config = it.next().map(PathBuf::from),
            "--sing-box" => sing_box = it.next().map(PathBuf::from).unwrap_or(sing_box),
            "--check" => check_only = true,
            other => {
                eprintln!("helper: unknown argument {other}");
                return ExitCode::from(2);
            }
        }
    }
    let Some(config) = config else {
        eprintln!("helper: --config is required (or use serve)");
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
    let err = Command::new(&sing_box)
        .arg("run")
        .arg("-c")
        .arg(&config)
        .exec();
    eprintln!("helper: exec {} failed: {err}", sing_box.display());
    ExitCode::from(1)
}

fn default_sing_box() -> PathBuf {
    env::var_os("EASYNET_SINGBOX")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/opt/homebrew/bin/sing-box"))
}
