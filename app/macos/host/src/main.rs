//! EasyNet macOS host (v0.2):
//! NSH TSX UI embedded with `nsh-platform-macos` `AppView`, Rust core from
//! `easynet-core` for inventory/SSH/deploy/profile/engine, and the privileged
//! tunnel helper over a Unix socket for real TUN/proxy sing-box sessions.

use std::{
    env, fs,
    io::{self, BufRead, BufReader, Read, Write},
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

use easynet_core::{
    deploy,
    engine::{self, Format, Mode, Options, Profile},
    inventory::{self, InventoryError, Privilege, Ssh, Target},
    profiles,
    remote::{self, Auth, Client, Endpoint, RemoteError, Trust},
    state::{self, Dirs},
};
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

fn describe_inventory(error: InventoryError) -> String {
    match error {
        InventoryError::Unsupported => {
            "the local inventory currently supports macOS (arm64/Intel) only".into()
        }
        InventoryError::UnsafePath => {
            "state directory permissions are unsafe (must be yours, mode 700, no ACLs, no symlinks)"
                .into()
        }
        InventoryError::Conflict | InventoryError::Busy => {
            "inventory was changed by another process; retry".into()
        }
        InventoryError::Refused => "already exists".into(),
        other => format!("inventory: {other}"),
    }
}

impl CoreState {
    fn snapshot(&self) -> Result<inventory::Snapshot, String> {
        let path = self.dirs.inventory();
        match fs::symlink_metadata(&path) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                self.dirs.ensure_root().map_err(|error| error.to_string())?;
                inventory::init(&path).map_err(describe_inventory)
            }
            _ => inventory::list(&path).map_err(describe_inventory),
        }
    }

    fn target(&self, id: &str) -> Result<Target, String> {
        let snapshot = self.snapshot()?;
        snapshot
            .targets
            .into_iter()
            .find(|target| target.id == id)
            .ok_or_else(|| format!("no server named {id:?}"))
    }

    fn ssh_status(&self) -> Value {
        let ssh_dir = self.dirs.root.join("ssh");
        let keys: Vec<String> = ["id_ed25519", "id_ecdsa", "id_rsa"]
            .into_iter()
            .filter(|name| ssh_dir.join(name).is_file())
            .map(str::to_string)
            .collect();
        let auth = Auth::discover_with_state(Some(&self.dirs.root));
        let configured = !keys.is_empty() || !auth.methods.is_empty();
        let detail = if !keys.is_empty() {
            format!("应用私钥：{}", keys.join(", "))
        } else if !auth.methods.is_empty() {
            "使用 ssh-agent 或 ~/.ssh 默认私钥".to_string()
        } else {
            "未找到 SSH 私钥；请导入未加密私钥或配置 ssh-agent".to_string()
        };
        json!({"configured": configured, "detail": detail, "keys": keys})
    }

    fn ssh_import_key(&self, data: &Value) -> Result<Value, String> {
        let key = string_field(data, "key")?;
        let trimmed = key.trim();
        if trimmed.is_empty()
            || !trimmed.contains("PRIVATE KEY-----")
            || trimmed.contains("ENCRYPTED")
        {
            return Err(
                "请粘贴未加密的 PEM/OpenSSH 私钥（-----BEGIN ... PRIVATE KEY-----）".into(),
            );
        }
        self.dirs.ensure_root().map_err(|error| error.to_string())?;
        let path = self.dirs.root.join("ssh").join("id_ed25519");
        state::write_secret(&path, format!("{trimmed}\n").as_bytes())
            .map_err(|error| error.to_string())?;
        Ok(json!({"message": "SSH 私钥已保存（仅本机，mode 600）"}))
    }

    fn ssh_remove_key(&self) -> Result<Value, String> {
        let ssh_dir = self.dirs.root.join("ssh");
        let mut removed = 0usize;
        for name in ["id_ed25519", "id_ecdsa", "id_rsa", "id_ed25519.pub"] {
            let path = ssh_dir.join(name);
            if fs::remove_file(&path).is_ok() {
                removed += 1;
            }
        }
        Ok(json!({"message": format!("已删除 {removed} 个应用 SSH 密钥文件")}))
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

    fn servers_value(&self) -> Result<Value, String> {
        let snapshot = self.snapshot()?;
        let mut servers = Vec::new();
        for target in &snapshot.targets {
            let profile = Profile::new(self.dirs.profile(&target.id));
            servers.push(json!({
                "id": target.id,
                "host": target.ssh.host,
                "port": target.ssh.port,
                "user": target.ssh.user,
                "profile_fetched": profile.has(Format::SingBox),
            }));
        }
        Ok(json!({
            "servers": servers,
            "vpn": self.vpn_payload(),
            "state_dir": self.dirs.root.display().to_string(),
            "mode": self.mode,
        }))
    }

    fn dial(&self, target: &Target) -> Result<Client, String> {
        let auth = Auth::discover_with_state(Some(&self.dirs.root));
        let hint = auth.hint.clone();
        let trust = Trust::new(self.dirs.known_hosts());
        match remote::dial(&endpoint(target), &trust, &auth) {
            Ok(client) => Ok(client),
            Err(error) => {
                if !hint.is_empty()
                    && !matches!(error, RemoteError::Untrusted | RemoteError::HostKeyChanged)
                {
                    Err(format!("{error} ({hint})"))
                } else {
                    Err(error.to_string())
                }
            }
        }
    }

    fn add_server(&self, data: &Value) -> Result<Value, String> {
        let id = string_field(data, "id")?;
        let host = string_field(data, "host")?;
        let user = data
            .get("user")
            .and_then(Value::as_str)
            .filter(|value| !value.is_empty())
            .unwrap_or("root")
            .to_string();
        let port = data.get("port").and_then(Value::as_i64).unwrap_or(22);
        if !inventory::valid_id(&id) {
            return Err("invalid NAME (letters, digits, - and _; must start with a letter)".into());
        }
        let target = Target {
            id: id.clone(),
            kind: "ExistingServer".into(),
            ssh: Ssh {
                host,
                port,
                user: user.clone(),
            },
            credential_ref: "cred_agent".into(),
            privilege: if user == "root" {
                Privilege {
                    mode: "effective-root".into(),
                    sudo_policy: String::new(),
                }
            } else {
                Privilege {
                    mode: "sudo".into(),
                    sudo_policy: "noninteractive-root".into(),
                }
            },
        };
        target.validate().map_err(|_| {
            "invalid server: HOST must be a DNS name or IPv4 address, port 1-65535, USER a POSIX login name"
                .to_string()
        })?;
        let snapshot = self.snapshot()?;
        inventory::mutate(
            &self.dirs.inventory(),
            "add",
            &id,
            target,
            snapshot.generation,
        )
        .map_err(describe_inventory)?;
        self.servers_value()
    }

    fn remove_server(&self, data: &Value) -> Result<Value, String> {
        let id = string_field(data, "id")?;
        self.target(&id)?;
        let snapshot = self.snapshot()?;
        inventory::mutate(
            &self.dirs.inventory(),
            "remove",
            &id,
            empty_target(),
            snapshot.generation,
        )
        .map_err(describe_inventory)?;
        self.servers_value()
    }

    fn probe_key(&self, data: &Value) -> Result<Value, String> {
        let id = string_field(data, "id")?;
        let target = self.target(&id)?;
        let ep = endpoint(&target);
        let key = remote::fetch_host_key(&ep)
            .map_err(|error| format!("could not read host key from {}: {error}", ep.addr()))?;
        let trust = Trust::new(self.dirs.known_hosts());
        let (trust_status, trust_detail) = match trust.check(&ep, &key) {
            Ok(()) => ("trusted", String::new()),
            Err(RemoteError::Untrusted) => ("untrusted", String::new()),
            Err(RemoteError::HostKeyChanged) => (
                "changed",
                "HOST KEY CHANGED: refusing to use this key".to_string(),
            ),
            Err(error) => ("error", error.to_string()),
        };
        let user_known = match remote::user_known_hosts(&ep, &key) {
            Ok(()) => "match",
            Err(RemoteError::HostKeyChanged) => "changed",
            _ => "missing",
        };
        Ok(json!({
            "id": id,
            "address": ep.addr(),
            "algorithm": key.algorithm,
            "fingerprint": key.fingerprint,
            "trust": trust_status,
            "trust_detail": trust_detail,
            "user_known_hosts": user_known,
        }))
    }

    fn trust_server(&self, data: &Value) -> Result<Value, String> {
        let id = string_field(data, "id")?;
        let expected = string_field(data, "fingerprint")?;
        let target = self.target(&id)?;
        let ep = endpoint(&target);
        let key = remote::fetch_host_key(&ep)
            .map_err(|error| format!("could not read host key from {}: {error}", ep.addr()))?;
        if key.fingerprint != expected {
            return Err(format!(
                "fingerprint mismatch: expected {expected}, server presents {}",
                key.fingerprint
            ));
        }
        let trust = Trust::new(self.dirs.known_hosts());
        match trust.check(&ep, &key) {
            Ok(()) => return Ok(json!({"message": format!("{id} is already trusted"), "servers": self.servers_value()?["servers"].clone()})),
            Err(RemoteError::HostKeyChanged) => {
                return Err(
                    "HOST KEY CHANGED: the server key differs from the trusted one; refusing to connect".into(),
                )
            }
            Err(RemoteError::Untrusted) => {}
            Err(error) => return Err(error.to_string()),
        }
        self.dirs.ensure_root().map_err(|error| error.to_string())?;
        trust.add(&ep, &key).map_err(|error| error.to_string())?;
        Ok(json!({
            "message": format!("trusted {id} ({})", key.fingerprint),
            "servers": self.servers_value()?["servers"].clone(),
        }))
    }

    fn check_server(&self, data: &Value) -> Result<Value, String> {
        let id = string_field(data, "id")?;
        let target = self.target(&id)?;
        let client = self.dial(&target)?;
        let command = format!("sh -c {}", remote::quote(deploy::PREFLIGHT_CMD));
        let output = client.output(&command).map_err(|e| e.to_string())?;
        let _ = client.close();
        let findings = deploy::evaluate(&output);
        let blocking = deploy::blocking(&findings);
        let list: Vec<Value> = findings
            .iter()
            .map(|f| json!({"name": f.name, "status": f.status, "detail": f.detail}))
            .collect();
        Ok(json!({"id": id, "findings": list, "blocking": blocking}))
    }

    fn status_server(&self, data: &Value) -> Result<Value, String> {
        let id = string_field(data, "id")?;
        let target = self.target(&id)?;
        let client = self.dial(&target)?;
        let sudo = target.privilege.mode == "sudo";
        let command = remote::as_root(sudo, &deploy::easynet_cmd(&["status"]));
        let output = client.output(&command).map_err(|e| e.to_string())?;
        let _ = client.close();
        Ok(json!({"id": id, "text": String::from_utf8_lossy(&output).into_owned()}))
    }

    fn logs_server(&self, data: &Value) -> Result<Value, String> {
        let id = string_field(data, "id")?;
        let service = data
            .get("service")
            .and_then(Value::as_str)
            .unwrap_or("")
            .trim()
            .to_string();
        let target = self.target(&id)?;
        let client = self.dial(&target)?;
        let sudo = target.privilege.mode == "sudo";
        let snippet = if service.is_empty() || service == "deploy" {
            "tail -n 120 /root/.easynet/logs/latest.log 2>/dev/null || echo 'no deploy log yet'"
                .to_string()
        } else {
            let unit = match service.as_str() {
                "xray" => "xray".to_string(),
                "hysteria2" => "hysteria-server".to_string(),
                "shadowsocks" => "shadowsocks-rust-server".to_string(),
                "wireguard" => "awg-quick@wg0".to_string(),
                "nginx" => "nginx".to_string(),
                "fail2ban" => "fail2ban".to_string(),
                other => {
                    if !valid_service(other) {
                        let _ = client.close();
                        return Err(format!("invalid service name {other:?}"));
                    }
                    other.to_string()
                }
            };
            format!("journalctl -u {} -n 120 --no-pager", remote::quote(&unit))
        };
        let command = remote::as_root(sudo, &snippet);
        let output = client.output(&command).map_err(|e| e.to_string())?;
        let _ = client.close();
        Ok(json!({"id": id, "text": String::from_utf8_lossy(&output).into_owned()}))
    }

    fn fetch_profile(&self, id: &str) -> Result<String, String> {
        let target = self.target(id)?;
        self.dirs.ensure_root().map_err(|error| error.to_string())?;
        let client = self.dial(&target)?;
        let result = fetch_profile_with(&client, &self.dirs, &target);
        let _ = client.close();
        result
    }

    fn subscription_links(&self, data: &Value) -> Result<Value, String> {
        let id = string_field(data, "id")?;
        let target = self.target(&id)?;
        self.dirs.ensure_root().map_err(|error| error.to_string())?;
        let client = self.dial(&target)?;
        let sudo = target.privilege.mode == "sudo";
        let command = remote::as_root(sudo, &deploy::subscription_links_cmd());
        let output = client.output(&command);
        let _ = client.close();
        let output = output.map_err(|error| error.to_string())?;
        let links = profiles::parse_server_links(&String::from_utf8_lossy(&output))?;
        Ok(json!({"id": id, "links": links}))
    }

    fn connect(&self, id: &str) -> Value {
        let prepared = (|| -> Result<String, String> {
            if profiles::valid_profile_id(id) {
                return profiles::service::rendered_config(&self.dirs, id)
                    .map_err(|error| error.to_string());
            }
            let target = self.target(id)?;
            let profile = Profile::new(self.dirs.profile(&target.id));
            if !profile.has(Format::SingBox) {
                return Err(format!(
                    "no sing-box config for {id}; run profile fetch first"
                ));
            }
            let source = state::read_secret(&profile.path(Format::SingBox))
                .map_err(|error| error.to_string())?;
            let config = engine::default_engine()
                .prepare(
                    &source,
                    Options {
                        listen_port: 17890,
                        mode: if self.mode == "tun" {
                            Mode::Tun
                        } else {
                            Mode::Proxy
                        },
                    },
                )
                .map_err(|error| error.to_string())?;
            Ok(String::from_utf8_lossy(&config).into_owned())
        })();
        let config_text = match prepared {
            Ok(config) => config,
            Err(error) => {
                let mut helper = self.helper.lock().unwrap_or_else(|e| e.into_inner());
                helper.status = "error".into();
                helper.detail = error;
                return self.vpn_payload_locked(&helper);
            }
        };
        let payload = {
            let mut helper = self.helper.lock().unwrap_or_else(|e| e.into_inner());
            helper.start(&config_text, &self.mode)
        };
        if payload.get("status").and_then(Value::as_str) == Some("connected") {
            *self.active_server.lock().unwrap_or_else(|e| e.into_inner()) = Some(id.to_string());
        }
        let mut helper = self.helper.lock().unwrap_or_else(|e| e.into_inner());
        let mut result = self.vpn_payload_locked(&helper);
        result["status"] = payload.get("status").cloned().unwrap_or(Value::Null);
        result["detail"] = payload.get("detail").cloned().unwrap_or(Value::Null);
        result["mode"] = payload.get("mode").cloned().unwrap_or(Value::Null);
        result["root"] = payload.get("root").cloned().unwrap_or(Value::Null);
        let _ = &mut helper;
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

fn empty_target() -> Target {
    Target {
        id: String::new(),
        kind: String::new(),
        ssh: Ssh {
            host: String::new(),
            port: 0,
            user: String::new(),
        },
        credential_ref: String::new(),
        privilege: Privilege {
            mode: String::new(),
            sudo_policy: String::new(),
        },
    }
}

fn string_field(data: &Value, key: &str) -> Result<String, String> {
    data.get(key)
        .and_then(Value::as_str)
        .map(str::to_string)
        .ok_or_else(|| format!("missing {key}"))
}

fn endpoint(target: &Target) -> Endpoint {
    Endpoint {
        host: target.ssh.host.clone(),
        port: target.ssh.port as u16,
        user: target.ssh.user.clone(),
    }
}

fn valid_service(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 64
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'@' | b'.' | b'_' | b'-'))
}

fn fetch_profile_with(client: &Client, dirs: &Dirs, target: &Target) -> Result<String, String> {
    let sudo = target.privilege.mode == "sudo";
    let output = client
        .output(&remote::as_root(
            sudo,
            &format!("cat {}/.env 2>/dev/null || true", deploy::INSTALL_DIR),
        ))
        .map_err(|e| e.to_string())?;
    let web_root = deploy::parse_env(&output).web_root();
    let dir = dirs.profile(&target.id);
    let mut got = Vec::new();
    for format in deploy::CLIENT_FORMATS {
        let mut out = Vec::new();
        let mut err = Vec::new();
        let code = client
            .run(
                &remote::as_root(sudo, &deploy::fetch_cmd(&web_root, format)),
                None,
                &mut out,
                &mut err,
            )
            .map_err(|e| e.to_string())?;
        let path = dir.join(format);
        if code == 3 {
            let _ = fs::remove_file(&path);
            continue;
        }
        if code != 0 {
            return Err(format!(
                "fetch {format} failed (exit {code}): {}",
                String::from_utf8_lossy(&err).trim()
            ));
        }
        state::write_secret(&path, &out).map_err(|e| e.to_string())?;
        got.push(format);
    }
    if got.is_empty() {
        return Err(format!(
            "no client configs found in {web_root} on the server; has deploy completed?"
        ));
    }
    Ok(format!("fetched {} into {}", got.join(", "), dir.display()))
}

struct EventWriter {
    host: nsh_engine::HostChannel,
    server: String,
}

impl Write for EventWriter {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        let text = String::from_utf8_lossy(buf).into_owned();
        let _ = self
            .host
            .send("deploy.log", json!({"server": self.server, "text": text}));
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

fn emit_log(host: &nsh_engine::HostChannel, server: &str, text: &str) {
    let _ = host.send("deploy.log", json!({"server": server, "text": text}));
}

fn deploy_with(
    state: &CoreState,
    host: &nsh_engine::HostChannel,
    id: &str,
    env_path: &str,
    profile_name: &str,
    source: Option<&str>,
) -> Result<String, String> {
    if !deploy::valid_profile(profile_name) {
        return Err("profile must be compat, balanced or strict".into());
    }
    let target = state.target(id)?;
    let env = deploy::read_env(Path::new(env_path)).map_err(|e| e.to_string())?;
    let root = match source.filter(|value| !value.trim().is_empty()) {
        Some(path) => PathBuf::from(path),
        None => deploy::find_source(&state.source_dir).map_err(|e| e.to_string())?,
    };
    if fs::metadata(root.join("server").join("deploy.sh")).is_err() {
        return Err(format!(
            "{} does not contain server/deploy.sh",
            root.display()
        ));
    }
    let archive = deploy::bundle(&root).map_err(|e| e.to_string())?;
    let client = state.dial(&target)?;
    let preflight = client
        .output(&format!("sh -c {}", remote::quote(deploy::PREFLIGHT_CMD)))
        .map_err(|e| e.to_string())?;
    let findings = deploy::evaluate(&preflight);
    let mut summary = String::new();
    for finding in &findings {
        summary.push_str(&format!(
            "{}\t{}\t{}\n",
            finding.status.to_uppercase(),
            finding.name,
            finding.detail
        ));
    }
    emit_log(host, id, &summary);
    if deploy::blocking(&findings) {
        let _ = client.close();
        return Err("preflight failed; nothing was changed on the server".into());
    }
    emit_log(
        host,
        id,
        &format!(
            "plan: profile={profile_name} source={} rev={} bundle={}KB env={}\n",
            root.display(),
            deploy::revision(&root),
            archive.len() / 1024,
            env.keys().join(" ")
        ),
    );
    let sudo = target.privilege.mode == "sudo";
    if let Err(error) = run_quiet_with(
        &client,
        &remote::as_root(sudo, &deploy::upload_scripts_cmd()),
        Some(&archive),
        "upload scripts",
    ) {
        let _ = client.close();
        return Err(error);
    }
    let env_content = env.with_profile(profile_name);
    if let Err(error) = run_quiet_with(
        &client,
        &remote::as_root(sudo, &deploy::upload_env_cmd()),
        Some(&env_content),
        "upload .env",
    ) {
        let _ = client.close();
        return Err(error);
    }
    emit_log(host, id, "running deploy.sh on the server ...\n");
    let mut stdout = EventWriter {
        host: host.clone(),
        server: id.into(),
    };
    let mut stderr = EventWriter {
        host: host.clone(),
        server: id.into(),
    };
    let code = match client.run(
        &remote::as_root(sudo, &deploy::run_deploy_cmd()),
        None,
        &mut stdout,
        &mut stderr,
    ) {
        Ok(code) => code,
        Err(error) => {
            let _ = client.close();
            return Err(format!(
                "connection lost during deploy ({error}); deploy.sh may still be running"
            ));
        }
    };
    if code != 0 {
        let _ = client.close();
        return Err(format!("deploy.sh exited with {code}; see the log above"));
    }
    emit_log(host, id, "\ndeploy finished; fetching client configs ...\n");
    let fetched = fetch_profile_with(&client, &state.dirs, &target);
    let _ = client.close();
    let fetched = fetched?;
    emit_log(host, id, &format!("{fetched}\n"));
    Ok(fetched)
}

fn run_quiet_with(
    client: &Client,
    command: &str,
    stdin: Option<&[u8]>,
    what: &str,
) -> Result<(), String> {
    let mut out = io::sink();
    let mut err = Vec::new();
    let mut reader = stdin.map(|bytes| bytes as &[u8]);
    let code = client
        .run(
            command,
            reader.as_mut().map(|r| r as &mut dyn Read),
            &mut out,
            &mut err,
        )
        .map_err(|error| format!("{what}: {error}"))?;
    if code != 0 {
        return Err(format!(
            "{what} failed (exit {code}): {}",
            String::from_utf8_lossy(&err).trim()
        ));
    }
    Ok(())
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
        host.handle("ssh.status", move |call| call.resolve(state.ssh_status()));
    }
    {
        let state = Arc::clone(&state);
        host.handle("ssh.import_key", move |call| {
            let data = call.data().clone();
            match state.ssh_import_key(&data) {
                Ok(value) => call.resolve(value),
                Err(error) => call.reject(error),
            }
        });
    }
    {
        let state = Arc::clone(&state);
        host.handle("ssh.remove_key", move |call| match state.ssh_remove_key() {
            Ok(value) => call.resolve(value),
            Err(error) => call.reject(error),
        });
    }
    {
        let state = Arc::clone(&state);
        let host_clone = host.clone();
        host.handle("app.info", move |call| {
            let mut info = json!({
                "host": "macos-rust",
                "mode": state.mode,
                "state_dir": state.dirs.root.display().to_string(),
                "source_dir": state.source_dir.display().to_string(),
            });
            info["vpn"] = state.vpn_payload();
            let _ = host_clone;
            call.resolve(info);
        });
    }
    {
        let state = Arc::clone(&state);
        host.handle("servers.list", move |call| match state.servers_value() {
            Ok(value) => call.resolve(value),
            Err(error) => call.reject(error),
        });
    }
    {
        let state = Arc::clone(&state);
        host.handle("server.add", move |call| {
            let data = call.data().clone();
            match state.add_server(&data) {
                Ok(value) => call.resolve(value),
                Err(error) => call.reject(error),
            }
        });
    }
    {
        let state = Arc::clone(&state);
        host.handle("server.remove", move |call| {
            let data = call.data().clone();
            match state.remove_server(&data) {
                Ok(value) => call.resolve(value),
                Err(error) => call.reject(error),
            }
        });
    }
    {
        let state = Arc::clone(&state);
        host.handle("server.probe", move |call| {
            let state = Arc::clone(&state);
            let data = call.data().clone();
            thread::spawn(move || match state.probe_key(&data) {
                Ok(value) => call.resolve(value),
                Err(error) => call.reject(error),
            });
        });
    }
    {
        let state = Arc::clone(&state);
        host.handle("server.trust", move |call| {
            let state = Arc::clone(&state);
            let data = call.data().clone();
            thread::spawn(move || match state.trust_server(&data) {
                Ok(value) => call.resolve(value),
                Err(error) => call.reject(error),
            });
        });
    }
    {
        let state = Arc::clone(&state);
        host.handle("server.check", move |call| {
            let state = Arc::clone(&state);
            let data = call.data().clone();
            thread::spawn(move || match state.check_server(&data) {
                Ok(value) => call.resolve(value),
                Err(error) => call.reject(error),
            });
        });
    }
    {
        let state = Arc::clone(&state);
        host.handle("server.status", move |call| {
            let state = Arc::clone(&state);
            let data = call.data().clone();
            thread::spawn(move || match state.status_server(&data) {
                Ok(value) => call.resolve(value),
                Err(error) => call.reject(error),
            });
        });
    }
    {
        let state = Arc::clone(&state);
        host.handle("server.logs", move |call| {
            let state = Arc::clone(&state);
            let data = call.data().clone();
            thread::spawn(move || match state.logs_server(&data) {
                Ok(value) => call.resolve(value),
                Err(error) => call.reject(error),
            });
        });
    }
    {
        let state = Arc::clone(&state);
        let events = host.clone();
        host.handle("profile.fetch", move |call| {
            let state = Arc::clone(&state);
            let events = events.clone();
            let data = call.data().clone();
            thread::spawn(move || {
                let id = match string_field(&data, "id") {
                    Ok(id) => id,
                    Err(error) => {
                        call.reject(error);
                        return;
                    }
                };
                match state.fetch_profile(&id) {
                    Ok(message) => {
                        let _ = events.send(
                            "deploy.log",
                            json!({"server": id, "text": format!("{message}\n")}),
                        );
                        match state.servers_value() {
                            Ok(mut value) => {
                                value["message"] = json!(message);
                                call.resolve(value);
                            }
                            Err(error) => call.reject(error),
                        }
                    }
                    Err(error) => call.reject(error),
                }
            });
        });
    }
    {
        let state = Arc::clone(&state);
        host.handle("subscription.server_links", move |call| {
            let data = call.data().clone();
            match state.subscription_links(&data) {
                Ok(value) => call.resolve(value),
                Err(error) => call.reject(error),
            }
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
        let state = Arc::clone(&state);
        let events = host.clone();
        host.handle("deploy.start", move |call| {
            let state = Arc::clone(&state);
            let events = events.clone();
            let data = call.data().clone();
            thread::spawn(move || {
                let id = match string_field(&data, "id") {
                    Ok(id) => id,
                    Err(error) => {
                        call.reject(error);
                        return;
                    }
                };
                let env_path = string_field(&data, "env_path").unwrap_or_default();
                let profile = data
                    .get("profile")
                    .and_then(Value::as_str)
                    .unwrap_or("compat")
                    .to_string();
                let source = data
                    .get("source")
                    .and_then(Value::as_str)
                    .map(str::to_string);
                match deploy_with(&state, &events, &id, &env_path, &profile, source.as_deref()) {
                    Ok(message) => match state.servers_value() {
                        Ok(mut value) => {
                            value["message"] = json!(message);
                            call.resolve(value);
                        }
                        Err(error) => call.reject(error),
                    },
                    Err(error) => call.reject(error),
                }
            });
        });
    }
    for method in [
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
        "ssh.generate_key",
        "deploy.quick",
        "profiles.list",
        "profiles.import",
        "profiles.refresh",
        "profiles.select_node",
        "profiles.delete",
        "profiles.export",
    ] {
        let state = Arc::clone(&state);
        host.handle(method, move |call| {
            let state = Arc::clone(&state);
            let method = method.to_string();
            let data = call.data().clone();
            thread::spawn(move || {
                let state_dir = state.dirs.root.to_string_lossy().to_string();
                let args = if data.is_null() {
                    "{}".to_string()
                } else {
                    data.to_string()
                };
                let response = easynet_mobile_bridge::call_json(&method, &args, &state_dir);
                match serde_json::from_str::<Value>(&response) {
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
                let id = match string_field(&data, "id") {
                    Ok(id) => id,
                    Err(error) => {
                        call.reject(error);
                        return;
                    }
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
                    match deploy_with(&state, &events, &server, &env_path, "compat", None) {
                        Ok(message) => eprintln!("[selftest] deploy OK: {message}"),
                        Err(error) => {
                            eprintln!("[selftest] deploy FAILED: {error}");
                            let _ = events.send("deploy.log", json!({"server": server, "text": format!("deploy FAILED: {error}\n")}));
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
