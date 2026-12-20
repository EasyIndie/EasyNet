//! EasyNet macOS host (v0.2):
//! NSH TSX UI embedded with `nsh-platform-macos` `AppView`, Rust core from
//! `easynet-core` for inventory/SSH/deploy/profile/engine, and the privileged
//! tunnel helper over a Unix socket for real TUN/proxy sing-box sessions.

use std::{
    env, fs,
    io::{BufRead, BufReader, Read, Write},
    net::TcpStream,
    os::unix::net::UnixStream,
    path::{Path, PathBuf},
    process::{Child, Command, ExitCode, Stdio},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::Duration,
};

use easynet_core::state::{self, Dirs};
use nsh_platform_macos::{AppOptions, AppSource, AssetBase, Bundle, run_app, set_ui_sets};
use serde_json::{Map, Value, json};

const PROXY_ADDR: &str = "127.0.0.1:17890";
const SYSTEM_SOCKET: &str = "/var/run/easynet-helper.sock";

fn resource_dir() -> Option<PathBuf> {
    let exe = env::current_exe().ok()?;
    let resources = exe.parent()?.parent()?.join("Resources");
    resources.is_dir().then_some(resources)
}

struct Args {
    state_dir: Option<String>,
    mode: String,
    bundle_dir: PathBuf,
    helper: PathBuf,
    sing_box: PathBuf,
    socket: PathBuf,
    source_dir: PathBuf,
    selftest: bool,
    selftest_server: Option<String>,
    selftest_deploy_env: Option<String>,
    http_check: Option<String>,
    background: bool,
}

impl Args {
    fn parse() -> Self {
        let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let resources = resource_dir();
        let mut state_dir = None;
        let mut mode = env::var("EASYNET_MODE").unwrap_or_else(|_| "tun".into());
        let default_bundle = resources
            .as_ref()
            .map(|dir| dir.join("ui").join("bundle"))
            .filter(|dir| dir.join("bundle.js").is_file())
            .unwrap_or_else(|| manifest_dir.join("../../ui/bundle"));
        let mut bundle_dir = env::var_os("EASYNET_NSH_BUNDLE")
            .map(PathBuf::from)
            .unwrap_or(default_bundle);
        let default_helper = resources
            .as_ref()
            .map(|dir| dir.join("easynet-tunnel-helper"))
            .filter(|path| path.is_file())
            .or_else(|| {
                env::current_exe()
                    .ok()
                    .and_then(|p| p.parent().map(|d| d.join("easynet-tunnel-helper")))
            })
            .unwrap_or_else(|| PathBuf::from("easynet-tunnel-helper"));
        let mut helper = env::var_os("EASYNET_HELPER")
            .map(PathBuf::from)
            .unwrap_or(default_helper);
        let default_sing_box = resources
            .as_ref()
            .map(|dir| dir.join("sing-box"))
            .filter(|path| path.is_file())
            .or_else(|| env::var_os("EASYNET_SINGBOX").map(PathBuf::from))
            .unwrap_or_else(|| PathBuf::from("/opt/homebrew/bin/sing-box"));
        let mut sing_box = default_sing_box;
        let default_socket = if PathBuf::from(SYSTEM_SOCKET).exists() {
            PathBuf::from(SYSTEM_SOCKET)
        } else {
            manifest_dir.join("../../dev-helper.sock")
        };
        let mut socket = env::var_os("EASYNET_HELPER_SOCKET")
            .map(PathBuf::from)
            .unwrap_or(default_socket);
        let mut source_dir = resources
            .as_ref()
            .filter(|dir| dir.join("server").join("deploy.sh").is_file())
            .cloned()
            .unwrap_or_else(|| manifest_dir.join("../../.."));
        let mut selftest = false;
        let mut selftest_server = None;
        let mut selftest_deploy_env = None;
        let mut http_check = None;
        let mut background = false;

        let mut it = env::args().skip(1);
        while let Some(arg) = it.next() {
            match arg.as_str() {
                "--state-dir" => state_dir = it.next(),
                "--mode" => mode = it.next().unwrap_or_else(|| "tun".into()),
                "--helper" => helper = it.next().map(PathBuf::from).unwrap_or(helper),
                "--sing-box" => sing_box = it.next().map(PathBuf::from).unwrap_or(sing_box),
                "--socket" => socket = it.next().map(PathBuf::from).unwrap_or(socket),
                "--bundle" => {
                    bundle_dir = it.next().map(PathBuf::from).unwrap_or(bundle_dir);
                }
                "--source" => {
                    source_dir = it.next().map(PathBuf::from).unwrap_or(source_dir);
                }
                "--selftest" => selftest = true,
                "--selftest-server" => selftest_server = it.next(),
                "--selftest-deploy-env" => selftest_deploy_env = it.next(),
                "--http-check" => http_check = it.next(),
                "--background" => background = true,
                other => eprintln!("[host] ignoring unknown argument {other}"),
            }
        }
        Self {
            state_dir,
            mode,
            bundle_dir,
            helper,
            sing_box,
            socket,
            source_dir,
            selftest,
            selftest_server,
            selftest_deploy_env,
            http_check,
            background,
        }
    }
}

struct Helper {
    socket: PathBuf,
    helper: PathBuf,
    sing_box: PathBuf,
    helper_log: PathBuf,
    child: Option<Child>,
    status: String,
    detail: String,
    mode: String,
    root: bool,
}

impl Helper {
    fn new(args: &Args, state_root: &Path) -> Self {
        Self {
            socket: args.socket.clone(),
            helper: args.helper.clone(),
            sing_box: args.sing_box.clone(),
            helper_log: state_root.join("logs").join("macos-helper.log"),
            child: None,
            status: "disconnected".into(),
            detail: String::new(),
            mode: args.mode.clone(),
            root: false,
        }
    }

    fn request(&self, request: &Value) -> Result<Value, String> {
        let mut stream = UnixStream::connect(&self.socket)
            .map_err(|e| format!("connect helper socket {}: {e}", self.socket.display()))?;
        stream.set_read_timeout(Some(Duration::from_secs(10))).ok();
        stream.set_write_timeout(Some(Duration::from_secs(5))).ok();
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

    fn ensure_started(&mut self) -> Result<(), String> {
        if self.request(&json!({"action": "status"})).is_ok() {
            return Ok(());
        }
        if self.socket == Path::new(SYSTEM_SOCKET) {
            return Err(format!(
                "privileged helper socket {} is not available; install/launch the helper with sudo",
                self.socket.display()
            ));
        }
        if let Some(parent) = self.helper_log.parent() {
            fs::create_dir_all(parent).map_err(|e| format!("create helper log dir: {e}"))?;
        }
        state::write_private(&self.helper_log, b"")
            .map_err(|e| format!("prepare helper log: {e}"))?;
        let log = fs::OpenOptions::new()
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
        self.child = Some(child);
        for _ in 0..40 {
            thread::sleep(Duration::from_millis(50));
            if self.request(&json!({"action": "status"})).is_ok() {
                return Ok(());
            }
        }
        Err("helper daemon did not start listening".into())
    }

    fn apply(&mut self, response: &Value) {
        if let Some(status) = response.get("status").and_then(Value::as_str) {
            self.status = status.to_string();
        }
        if let Some(detail) = response.get("detail").and_then(Value::as_str) {
            self.detail = detail.to_string();
        }
        if let Some(mode) = response.get("mode").and_then(Value::as_str) {
            self.mode = mode.to_string();
        }
        if let Some(root) = response.get("root").and_then(Value::as_bool) {
            self.root = root;
        }
    }

    fn refresh(&mut self) -> bool {
        match self.request(&json!({"action": "status"})) {
            Ok(response) => {
                self.apply(&response);
                true
            }
            Err(_) => false,
        }
    }

    fn start(&mut self, config: &str, mode: &str) -> Value {
        if let Err(error) = self.ensure_started() {
            self.status = "error".into();
            self.detail = error;
            return self.response_payload();
        }
        match self.request(&json!({"action":"start","config":config,"mode":mode})) {
            Ok(response) => self.apply(&response),
            Err(error) => {
                self.status = "error".into();
                self.detail = error;
            }
        }
        self.response_payload()
    }

    fn stop(&mut self) -> Value {
        if let Ok(response) = self.request(&json!({"action":"stop"})) {
            self.apply(&response);
        } else {
            self.status = "disconnected".into();
            self.detail.clear();
        }
        self.response_payload()
    }

    fn response_payload(&self) -> Value {
        json!({
            "status": self.status,
            "mode": self.mode,
            "detail": self.detail,
            "root": self.root,
        })
    }

    fn shutdown(&mut self) {
        let _ = self.request(&json!({"action":"shutdown"}));
        if let Some(mut child) = self.child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

impl Drop for Helper {
    fn drop(&mut self) {
        self.shutdown();
    }
}

struct CoreState {
    dirs: Dirs,
    mode: String,
    helper: Mutex<Helper>,
    active_server: Mutex<Option<String>>,
    source_dir: PathBuf,
}

impl CoreState {
    fn state_dir(&self) -> String {
        self.dirs.root.to_string_lossy().to_string()
    }

    fn vpn_payload_locked(&self, helper: &Helper) -> Value {
        let mut payload = helper.response_payload();
        let active = self
            .active_server
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone();
        payload["server"] = json!(active);
        payload["helper_socket"] = json!(helper.socket.display().to_string());
        payload
    }

    fn vpn_payload(&self) -> Value {
        let mut helper = self.helper.lock().unwrap_or_else(|e| e.into_inner());
        let reachable = helper.refresh();
        let mut payload = self.vpn_payload_locked(&helper);
        if !reachable {
            payload["detail"] = json!("helper is not running");
        }
        payload
    }

    fn connect(&self, id: &str) -> Value {
        let prepared = (|| -> Result<String, String> {
            let args = json!({"id": id}).to_string();
            let response =
                easynet_mobile_bridge::call_json("vpn.prepare", &args, &self.state_dir());
            let value: Value = serde_json::from_str(&response)
                .map_err(|error| format!("invalid bridge response: {error}"))?;
            if value.get("ok").and_then(Value::as_bool) != Some(true) {
                return Err(value
                    .get("error")
                    .and_then(Value::as_str)
                    .unwrap_or("VPN prepare failed")
                    .to_string());
            }
            value
                .get("result")
                .and_then(|result| result.get("config"))
                .and_then(Value::as_str)
                .map(str::to_string)
                .ok_or_else(|| "EasyNet core returned an empty VPN config".to_string())
        })();
        let config_text = match prepared {
            Ok(config) => config,
            Err(error) => {
                let mut helper = self.helper.lock().unwrap_or_else(|e| e.into_inner());
                let _ = helper.stop();
                *self.active_server.lock().unwrap_or_else(|e| e.into_inner()) = None;
                helper.status = "error".into();
                helper.detail = error;
                return self.vpn_payload_locked(&helper);
            }
        };
        let payload = {
            let mut helper = self.helper.lock().unwrap_or_else(|e| e.into_inner());
            helper.start(&config_text, &self.mode)
        };
        *self.active_server.lock().unwrap_or_else(|e| e.into_inner()) =
            if payload.get("status").and_then(Value::as_str) == Some("connected") {
                Some(id.to_string())
            } else {
                None
            };
        let helper = self.helper.lock().unwrap_or_else(|e| e.into_inner());
        let mut result = self.vpn_payload_locked(&helper);
        result["status"] = payload.get("status").cloned().unwrap_or(Value::Null);
        result["detail"] = payload.get("detail").cloned().unwrap_or(Value::Null);
        result["mode"] = payload.get("mode").cloned().unwrap_or(Value::Null);
        result["root"] = payload.get("root").cloned().unwrap_or(Value::Null);
        result
    }

    fn disconnect(&self) -> Value {
        {
            let mut helper = self.helper.lock().unwrap_or_else(|e| e.into_inner());
            let _ = helper.stop();
        }
        *self.active_server.lock().unwrap_or_else(|e| e.into_inner()) = None;
        self.vpn_payload()
    }
}

fn resolve_bridge_response(response: &str, call: nsh_engine::HostCall) {
    match serde_json::from_str::<Value>(response) {
        Ok(value) if value.get("ok").and_then(Value::as_bool) == Some(true) => {
            call.resolve(value.get("result").cloned().unwrap_or(Value::Null));
        }
        Ok(value) => call.reject(
            value
                .get("error")
                .and_then(Value::as_str)
                .unwrap_or("bridge error")
                .to_string(),
        ),
        Err(error) => call.reject(error.to_string()),
    }
}

fn qr_helper() -> PathBuf {
    if let Some(path) = env::var_os("EASYNET_QR_HELPER").map(PathBuf::from) {
        return path;
    }
    if let Some(dir) = resource_dir() {
        let bundled = dir.join("easynet-qr-scan");
        if bundled.is_file() {
            return bundled;
        }
    }
    let dev = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../qr-scan/easynet-qr-scan");
    if dev.is_file() {
        dev
    } else {
        PathBuf::from("easynet-qr-scan")
    }
}

fn probe_proxy_http(target: &str) -> Result<String, String> {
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
    let body = response
        .split("\r\n\r\n")
        .nth(1)
        .unwrap_or("")
        .trim()
        .to_string();
    if first.contains(" 200 ") || first.contains(" 301 ") {
        Ok(format!("{first} body={body}"))
    } else {
        Err(format!("unexpected response: {first:?}"))
    }
}

fn probe_direct_http(target: &str) -> Result<String, String> {
    let mut stream =
        TcpStream::connect((target, 80)).map_err(|e| format!("connect {target}:80: {e}"))?;
    stream
        .set_read_timeout(Some(Duration::from_secs(8)))
        .map_err(|e| format!("set timeout: {e}"))?;
    write!(
        stream,
        "GET / HTTP/1.1\r\nHost: {target}\r\nConnection: close\r\n\r\n"
    )
    .map_err(|e| format!("write request: {e}"))?;
    let mut response = String::new();
    stream
        .read_to_string(&mut response)
        .map_err(|e| format!("read response: {e}"))?;
    let first = response.lines().next().unwrap_or("").trim().to_string();
    let body = response
        .split("\r\n\r\n")
        .nth(1)
        .unwrap_or("")
        .trim()
        .to_string();
    if first.contains(" 200 ") {
        Ok(format!("{first} body={body}"))
    } else {
        Err(format!("unexpected response: {first:?}"))
    }
}

fn main() -> ExitCode {
    let args = Args::parse();
    let dirs = match Dirs::resolve(args.state_dir.as_deref()) {
        Ok(dirs) => dirs,
        Err(error) => {
            eprintln!("[host] invalid state dir: {error}");
            return ExitCode::from(2);
        }
    };
    let state_root_for_helper = dirs.root.clone();
    if let Err(error) = state::init_platform_secret_key() {
        eprintln!("[host] secret storage key unavailable, falling back to plaintext: {error}");
    } else if let Err(error) = state::migrate_plaintext_secrets(&dirs.root) {
        eprintln!("[host] secret migration failed: {error}");
    }
    let bundle_dir = args.bundle_dir.clone();
    let bundle_js = bundle_dir.join("bundle.js");
    let bundle = match Bundle::read(&bundle_js) {
        Ok(bundle) => bundle,
        Err(error) => {
            eprintln!("[host] cannot read bundle {}: {error}", bundle_js.display());
            return ExitCode::from(1);
        }
    };
    set_ui_sets(vec![nsh_base::registry()]);

    let state = Arc::new(CoreState {
        dirs,
        mode: args.mode.clone(),
        helper: Mutex::new(Helper::new(&args, &state_root_for_helper)),
        active_server: Mutex::new(None),
        source_dir: args.source_dir.clone(),
    });
    let mut options = AppOptions {
        title: "EasyNet".into(),
        size: (820, 880),
        background: args.background || args.selftest,
        asset_base: Some(AssetBase::Directory(bundle_dir.join("assets"))),
        ..AppOptions::default()
    };
    let host = options.host.clone();
    host.set_params(Map::from_iter([
        ("host".to_string(), json!("macos-rust")),
        ("mode".to_string(), json!(args.mode)),
        (
            "state_dir".to_string(),
            json!(state.dirs.root.display().to_string()),
        ),
        (
            "source_dir".to_string(),
            json!(state.source_dir.display().to_string()),
        ),
        (
            "helper_socket".to_string(),
            json!(args.socket.display().to_string()),
        ),
        (
            "locale".to_string(),
            json!(
                std::env::var("LC_ALL")
                    .or_else(|_| std::env::var("LANG"))
                    .unwrap_or_else(|_| "en_US.UTF-8".to_string())
            ),
        ),
    ]));

    {
        let state = Arc::clone(&state);
        host.handle("app.info", move |call| {
            let info = json!({
                "host": "macos-rust",
                "mode": state.mode,
                "state_dir": state.state_dir(),
                "source_dir": state.source_dir.display().to_string(),
                "vpn": state.vpn_payload(),
            });
            call.resolve(info);
        });
    }
    {
        host.handle("clipboard.write", move |call| {
            let text = call
                .data()
                .get("text")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string();
            if text.is_empty() {
                call.reject("missing text".to_string());
                return;
            }
            thread::spawn(move || {
                let result = (|| -> Result<(), String> {
                    let mut child = Command::new("pbcopy")
                        .stdin(Stdio::piped())
                        .spawn()
                        .map_err(|error| format!("cannot run pbcopy: {error}"))?;
                    if let Some(mut stdin) = child.stdin.take() {
                        stdin
                            .write_all(text.as_bytes())
                            .map_err(|error| format!("cannot write clipboard: {error}"))?;
                    }
                    let status = child
                        .wait()
                        .map_err(|error| format!("cannot wait for pbcopy: {error}"))?;
                    if !status.success() {
                        return Err(format!("pbcopy exited with {status}"));
                    }
                    Ok(())
                })();
                match result {
                    Ok(()) => call.resolve(json!({"message": "copied"})),
                    Err(error) => call.reject(error),
                }
            });
        });
    }
    {
        host.handle("qr.scan", move |call| {
            thread::spawn(move || {
                let helper = qr_helper();
                match Command::new(&helper).output() {
                    Ok(output) if output.status.success() => {
                        let text = String::from_utf8_lossy(&output.stdout).trim().to_string();
                        if text.is_empty() {
                            call.reject("二维码内容为空".to_string());
                        } else {
                            call.resolve(json!({"text": text}));
                        }
                    }
                    Ok(output) => {
                        let error = String::from_utf8_lossy(&output.stderr).trim().to_string();
                        call.reject(if error.is_empty() {
                            "已取消扫描二维码".to_string()
                        } else {
                            error
                        });
                    }
                    Err(error) => {
                        call.reject(format!(
                            "无法启动 macOS 扫码组件 {}: {error}",
                            helper.display()
                        ));
                    }
                }
            });
        });
    }
    {
        let state = Arc::clone(&state);
        host.handle("servers.list", move |call| {
            let state = Arc::clone(&state);
            thread::spawn(move || {
                let response =
                    easynet_mobile_bridge::call_json("servers.list", "{}", &state.state_dir());
                match serde_json::from_str::<Value>(&response) {
                    Ok(mut value) if value.get("ok").and_then(Value::as_bool) == Some(true) => {
                        let mut result = value
                            .get_mut("result")
                            .map(Value::take)
                            .unwrap_or(Value::Null);
                        result["vpn"] = state.vpn_payload();
                        result["mode"] = json!(state.mode);
                        result["state_dir"] = json!(state.state_dir());
                        call.resolve(result);
                    }
                    other => match other {
                        Ok(value) => call.reject(
                            value
                                .get("error")
                                .and_then(Value::as_str)
                                .unwrap_or("bridge error")
                                .to_string(),
                        ),
                        Err(error) => call.reject(error.to_string()),
                    },
                }
            });
        });
    }
    for method in [
        "ssh.status",
        "ssh.import_key",
        "ssh.remove_key",
        "ssh.generate_key",
        "server.add",
        "server.remove",
        "server.probe",
        "server.trust",
        "server.check",
        "server.status",
        "server.logs",
        "server.verify",
        "profile.fetch",
        "subscription.server_links",
        "profiles.list",
        "profiles.import",
        "profiles.refresh",
        "profiles.select_node",
        "profiles.delete",
        "profiles.export",
        "cloud.status",
        "cloud.accounts",
        "cloud.auth",
        "cloud.plans",
        "cloud.regions",
        "cloud.os",
        "cloud.instances",
        "cloud.managed",
        "cloud.create",
        "cloud.destroy",
        "cloud.logout",
        "cost.list",
        "cost.add",
        "cost.remove",
        "billing.fetch",
        "backup.list",
        "backup.create",
        "backup.restore",
        "dns.status",
        "dns.auth",
        "dns.records",
        "dns.set",
        "dns.logout",
        "dns.oauth_exchange",
    ] {
        let state = Arc::clone(&state);
        host.handle(method, move |call| {
            let state = Arc::clone(&state);
            let method = method.to_string();
            let args = if call.data().is_null() {
                "{}".to_string()
            } else {
                call.data().to_string()
            };
            thread::spawn(move || {
                let response = easynet_mobile_bridge::call_json(&method, &args, &state.state_dir());
                resolve_bridge_response(&response, call);
            });
        });
    }
    for method in ["deploy.start", "deploy.quick"] {
        let state = Arc::clone(&state);
        let events = host.clone();
        host.handle(method, move |call| {
            let state = Arc::clone(&state);
            let events = events.clone();
            let method = method.to_string();
            let args = if call.data().is_null() {
                "{}".to_string()
            } else {
                call.data().to_string()
            };
            let id = call
                .data()
                .get("id")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string();
            thread::spawn(move || {
                let mut on_event = |chunk: &str| {
                    let _ = events.send("deploy.log", json!({"server": id, "text": chunk}));
                };
                let response = easynet_mobile_bridge::call_json_with_events(
                    &method,
                    &args,
                    &state.state_dir(),
                    &mut on_event,
                );
                resolve_bridge_response(&response, call);
            });
        });
    }
    {
        let state = Arc::clone(&state);
        let events = host.clone();
        host.handle("vpn.status", move |call| {
            let state = Arc::clone(&state);
            let events = events.clone();
            thread::spawn(move || {
                let payload = state.vpn_payload();
                let _ = events.send("vpn.status", payload.clone());
                call.resolve(payload);
            });
        });
    }
    {
        let state = Arc::clone(&state);
        let events = host.clone();
        host.handle("vpn.connect", move |call| {
            let state = Arc::clone(&state);
            let events = events.clone();
            let data = call.data().clone();
            thread::spawn(move || {
                let id = data.get("id").and_then(Value::as_str).map(str::to_string);
                let Some(id) = id else {
                    call.reject("missing id".to_string());
                    return;
                };
                let payload = state.connect(&id);
                let _ = events.send("vpn.status", payload.clone());
                call.resolve(payload);
            });
        });
    }
    {
        let state = Arc::clone(&state);
        let events = host.clone();
        host.handle("vpn.disconnect", move |call| {
            let state = Arc::clone(&state);
            let events = events.clone();
            thread::spawn(move || {
                let payload = state.disconnect();
                let _ = events.send("vpn.status", payload.clone());
                call.resolve(payload);
            });
        });
    }
    {
        host.handle("bridge.event", move |call| {
            eprintln!("[host] bridge.event: {}", call.data());
            call.resolve(Value::Null);
        });
    }
    {
        let state = Arc::clone(&state);
        let events = host.clone();
        let selftest = args.selftest;
        let selftest_server = args.selftest_server.clone();
        let selftest_deploy_env = args.selftest_deploy_env.clone();
        let http_check = args.http_check.clone();
        let mode = args.mode.clone();
        let ran = Arc::new(AtomicBool::new(false));
        host.handle("bridge.ready", move |call| {
            eprintln!("[host] bridge.ready: {}", call.data());
            call.resolve(Value::Null);
            if !selftest || ran.swap(true, Ordering::SeqCst) {
                return;
            }
            let Some(server) = selftest_server.clone() else {
                eprintln!("[selftest] missing --selftest-server");
                thread::sleep(Duration::from_millis(300));
                nsh_platform_macos::quit_app();
                return;
            };
            let state = Arc::clone(&state);
            let events = events.clone();
            let selftest_deploy_env = selftest_deploy_env.clone();
            let http_check = http_check.clone();
            let mode = mode.clone();
            thread::spawn(move || {
                thread::sleep(Duration::from_millis(400));
                if let Some(env_path) = selftest_deploy_env {
                    eprintln!("[selftest] deploying {server} with {env_path}");
                    let args = json!({
                        "id": server,
                        "env_path": env_path,
                        "profile": "compat",
                    })
                    .to_string();
                    let events_for_log = events.clone();
                    let server_for_log = server.clone();
                    let mut on_event = |chunk: &str| {
                        let _ = events_for_log.send(
                            "deploy.log",
                            json!({"server": server_for_log, "text": chunk}),
                        );
                    };
                    let response = easynet_mobile_bridge::call_json_with_events(
                        "deploy.start",
                        &args,
                        &state.state_dir(),
                        &mut on_event,
                    );
                    match serde_json::from_str::<Value>(&response) {
                        Ok(value) if value.get("ok").and_then(Value::as_bool) == Some(true) => {
                            eprintln!("[selftest] deploy OK");
                        }
                        Ok(value) => {
                            let error = value
                                .get("error")
                                .and_then(Value::as_str)
                                .unwrap_or("bridge error");
                            eprintln!("[selftest] deploy FAILED: {error}");
                            let _ = events.send(
                                "deploy.log",
                                json!({"server": server, "text": format!("deploy FAILED: {error}\n")}),
                            );
                            thread::sleep(Duration::from_millis(300));
                            nsh_platform_macos::quit_app();
                            return;
                        }
                        Err(error) => {
                            eprintln!("[selftest] deploy FAILED: {error}");
                            thread::sleep(Duration::from_millis(300));
                            nsh_platform_macos::quit_app();
                            return;
                        }
                    }
                }
                eprintln!("[selftest] connecting {server} mode={mode}");
                let payload = state.connect(&server);
                eprintln!("[selftest] connect result: {payload}");
                let _ = events.send("vpn.status", payload.clone());
                if payload.get("status").and_then(Value::as_str) == Some("connected")
                    && let Some(target) = http_check
                {
                    let mut last_error = String::new();
                    let mut ok = false;
                    for _ in 0..12 {
                        let result = if mode == "proxy" {
                            probe_proxy_http(&target)
                        } else {
                            probe_direct_http(&target)
                        };
                        match result {
                            Ok(first) => {
                                eprintln!("[selftest] HTTP check OK: {first}");
                                ok = true;
                                break;
                            }
                            Err(error) => {
                                last_error = error;
                                thread::sleep(Duration::from_millis(300));
                            }
                        }
                    }
                    if !ok {
                        eprintln!("[selftest] HTTP check FAILED: {last_error}");
                    }
                }
                thread::sleep(Duration::from_millis(700));
                let stopped = state.disconnect();
                eprintln!("[selftest] disconnect result: {stopped}");
                let _ = events.send("vpn.status", stopped);
                thread::sleep(Duration::from_millis(400));
                eprintln!("[selftest] done");
                nsh_platform_macos::quit_app();
            });
        });
    }

    options.host = host;
    eprintln!(
        "[host] starting: mode={} state={} source={} socket={} selftest={}",
        args.mode,
        state.dirs.root.display(),
        state.source_dir.display(),
        args.socket.display(),
        args.selftest
    );
    let code = run_app(AppSource::Bundle(bundle), options);
    {
        let mut helper = state.helper.lock().unwrap_or_else(|e| e.into_inner());
        helper.shutdown();
    }
    code
}
