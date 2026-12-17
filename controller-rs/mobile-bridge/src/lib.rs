//! JSON-in/JSON-out bridge shared by the mobile hosts (Android JNI, iOS FFI).
//!
//! The Swift/Kotlin hosts and the shared NSH UI only speak one entry point:
//! `call_json(method, args_json, state_dir) -> {"ok":...}`.

use std::fs;
use std::path::{Path, PathBuf};

use easynet_core::{
    deploy,
    engine::{self, Mode, Options, Profile},
    inventory::{self, InventoryError, Privilege, Ssh, Target},
    remote::{self, Auth, AuthMethod, Client, Endpoint, RemoteError, Trust},
    state::{self, Dirs},
};
use serde_json::{Value, json};

pub fn call_json(method: &str, args: &str, state_dir: &str) -> String {
    let body = match handle_call(method, args, state_dir) {
        Ok(result) => json!({"ok": true, "result": result}),
        Err(error) => json!({"ok": false, "error": error}),
    };
    body.to_string()
}

fn handle_call(method: &str, args: &str, state_dir: &str) -> Result<Value, String> {
    let data: Value = serde_json::from_str(args).map_err(|e| format!("invalid args: {e}"))?;
    let root = PathBuf::from(state_dir);
    let dirs = Dirs::resolve(root.to_str()).map_err(|e| e.to_string())?;
    match method {
        "servers.list" => servers_value(&dirs),
        "server.add" => add_server(&dirs, &data),
        "server.remove" => remove_server(&dirs, &data),
        "server.probe" => probe_key(&dirs, &data),
        "server.trust" => trust_server(&dirs, &data),
        "server.check" => check_server(&dirs, &data),
        "server.status" => status_server(&dirs, &data),
        "server.logs" => logs_server(&dirs, &data),
        "profile.fetch" => {
            let id = string_field(&data, "id")?;
            let message = fetch_profile(&dirs, &id)?;
            let mut value = servers_value(&dirs)?;
            value["message"] = json!(message);
            Ok(value)
        }
        "deploy.start" => deploy_server(&dirs, &data),
        "vpn.prepare" => prepare_vpn(&dirs, &data),
        "ssh.status" => {
            let ssh_dir = dirs.root.join("ssh");
            let keys: Vec<String> = ["id_ed25519", "id_ecdsa", "id_rsa"]
                .into_iter()
                .filter(|name| ssh_dir.join(name).is_file())
                .map(str::to_string)
                .collect();
            let configured = !keys.is_empty();
            let detail = if configured {
                format!("应用私钥：{}", keys.join(", "))
            } else {
                "未配置 SSH 私钥；请导入未加密 OpenSSH/PEM 私钥".to_string()
            };
            Ok(json!({"configured": configured, "detail": detail, "keys": keys}))
        }
        "ssh.import_key" => {
            let key = string_field(&data, "key")?;
            let trimmed = key.trim();
            if trimmed.is_empty()
                || !trimmed.contains("PRIVATE KEY-----")
                || trimmed.contains("ENCRYPTED")
            {
                return Err("请粘贴未加密的 PEM/OpenSSH 私钥".into());
            }
            let ssh_dir = dirs.root.join("ssh");
            fs::create_dir_all(&ssh_dir).map_err(|e| e.to_string())?;
            state::write_private(
                &ssh_dir.join("id_ed25519"),
                format!("{trimmed}\n").as_bytes(),
            )
            .map_err(|e| e.to_string())?;
            Ok(json!({"message": "SSH 私钥已保存（仅本机，mode 600）"}))
        }
        "ssh.remove_key" => {
            let ssh_dir = dirs.root.join("ssh");
            let mut removed = 0usize;
            for name in ["id_ed25519", "id_ecdsa", "id_rsa"] {
                if fs::remove_file(ssh_dir.join(name)).is_ok() {
                    removed += 1;
                }
            }
            Ok(json!({"message": format!("已删除 {removed} 个应用 SSH 私钥文件")}))
        }
        _ => Err(format!("unknown method: {method}")),
    }
}

fn describe_inventory(error: InventoryError) -> String {
    match error {
        InventoryError::Unsupported => "inventory is not supported on this platform".into(),
        InventoryError::UnsafePath => "state directory permissions are unsafe".into(),
        InventoryError::Conflict | InventoryError::Busy => {
            "inventory was changed by another process; retry".into()
        }
        InventoryError::Refused => "already exists".into(),
        other => format!("inventory: {other}"),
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

fn desktop_dirs(dirs: &Dirs) -> Result<inventory::Snapshot, String> {
    let path = dirs.inventory();
    match fs::symlink_metadata(&path) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            dirs.ensure_root().map_err(|e| e.to_string())?;
            inventory::init(&path).map_err(describe_inventory)
        }
        _ => inventory::list(&path).map_err(describe_inventory),
    }
}

fn target(dirs: &Dirs, id: &str) -> Result<Target, String> {
    let snapshot = desktop_dirs(dirs)?;
    snapshot
        .targets
        .into_iter()
        .find(|target| target.id == id)
        .ok_or_else(|| format!("no server named {id:?}"))
}

fn servers_value(dirs: &Dirs) -> Result<Value, String> {
    let snapshot = desktop_dirs(dirs)?;
    let mut servers = Vec::new();
    for target in &snapshot.targets {
        let profile = Profile::new(dirs.profile(&target.id));
        servers.push(json!({
            "id": target.id,
            "host": target.ssh.host,
            "port": target.ssh.port,
            "user": target.ssh.user,
            "profile_fetched": profile.has(engine::Format::SingBox),
        }));
    }
    Ok(json!({"servers": servers}))
}

fn add_server(dirs: &Dirs, data: &Value) -> Result<Value, String> {
    let id = string_field(data, "id")?;
    let host = string_field(data, "host")?;
    let user = data
        .get("user")
        .and_then(Value::as_str)
        .filter(|v| !v.is_empty())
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
    let snapshot = desktop_dirs(dirs)?;
    inventory::mutate(&dirs.inventory(), "add", &id, target, snapshot.generation)
        .map_err(describe_inventory)?;
    servers_value(dirs)
}

fn remove_server(dirs: &Dirs, data: &Value) -> Result<Value, String> {
    let id = string_field(data, "id")?;
    target(dirs, &id)?;
    let snapshot = desktop_dirs(dirs)?;
    inventory::mutate(
        &dirs.inventory(),
        "remove",
        &id,
        empty_target(),
        snapshot.generation,
    )
    .map_err(describe_inventory)?;
    servers_value(dirs)
}

fn mobile_auth(dirs: &Dirs) -> Auth {
    let mut methods = Vec::new();
    let ssh_dir = dirs.root.join("ssh");
    for name in ["id_ed25519", "id_ecdsa", "id_rsa"] {
        let path = ssh_dir.join(name);
        if let Ok(key) = fs::read_to_string(&path) {
            methods.push(AuthMethod::Memory { key });
        }
    }
    Auth {
        methods,
        hint: String::new(),
    }
}

fn dial(dirs: &Dirs, target: &Target) -> Result<Client, String> {
    let auth = mobile_auth(dirs);
    let trust = Trust::new(dirs.known_hosts());
    match remote::dial(&endpoint(target), &trust, &auth) {
        Ok(client) => Ok(client),
        Err(error) => {
            if matches!(error, RemoteError::Untrusted | RemoteError::HostKeyChanged) {
                Err(error.to_string())
            } else if auth.methods.is_empty() {
                Err(format!(
                    "{error}; import an SSH private key into the app first"
                ))
            } else if !auth.hint.is_empty() {
                Err(format!("{error} ({})", auth.hint))
            } else {
                Err(error.to_string())
            }
        }
    }
}

fn probe_key(dirs: &Dirs, data: &Value) -> Result<Value, String> {
    let id = string_field(data, "id")?;
    let target = target(dirs, &id)?;
    let ep = endpoint(&target);
    let key = remote::fetch_host_key(&ep)
        .map_err(|e| format!("could not read host key from {}: {e}", ep.addr()))?;
    let trust = Trust::new(dirs.known_hosts());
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

fn trust_server(dirs: &Dirs, data: &Value) -> Result<Value, String> {
    let id = string_field(data, "id")?;
    let expected = string_field(data, "fingerprint")?;
    let target = target(dirs, &id)?;
    let ep = endpoint(&target);
    let key = remote::fetch_host_key(&ep)
        .map_err(|e| format!("could not read host key from {}: {e}", ep.addr()))?;
    if key.fingerprint != expected {
        return Err(format!(
            "fingerprint mismatch: expected {expected}, server presents {}",
            key.fingerprint
        ));
    }
    let trust = Trust::new(dirs.known_hosts());
    match trust.check(&ep, &key) {
        Ok(()) => {
            return Ok(
                json!({"message": format!("{id} is already trusted"), "servers": servers_value(dirs)?["servers"].clone()}),
            );
        }
        Err(RemoteError::HostKeyChanged) => return Err(
            "HOST KEY CHANGED: the server key differs from the trusted one; refusing to connect"
                .into(),
        ),
        Err(RemoteError::Untrusted) => {}
        Err(error) => return Err(error.to_string()),
    }
    dirs.ensure_root().map_err(|e| e.to_string())?;
    trust.add(&ep, &key).map_err(|e| e.to_string())?;
    Ok(json!({
        "message": format!("trusted {id} ({})", key.fingerprint),
        "servers": servers_value(dirs)?["servers"].clone(),
    }))
}

fn check_server(dirs: &Dirs, data: &Value) -> Result<Value, String> {
    let id = string_field(data, "id")?;
    let target = target(dirs, &id)?;
    let client = dial(dirs, &target)?;
    let out = client
        .output(&format!("sh -c {}", remote::quote(deploy::PREFLIGHT_CMD)))
        .map_err(|e| e.to_string())?;
    let _ = client.close();
    let findings = deploy::evaluate(&out);
    let blocking = deploy::blocking(&findings);
    let list: Vec<Value> = findings
        .iter()
        .map(|f| json!({"name": f.name, "status": f.status, "detail": f.detail}))
        .collect();
    Ok(json!({"id": id, "findings": list, "blocking": blocking}))
}

fn status_server(dirs: &Dirs, data: &Value) -> Result<Value, String> {
    let id = string_field(data, "id")?;
    let target = target(dirs, &id)?;
    let client = dial(dirs, &target)?;
    let sudo = target.privilege.mode == "sudo";
    let out = client
        .output(&remote::as_root(sudo, &deploy::easynet_cmd(&["status"])))
        .map_err(|e| e.to_string())?;
    let _ = client.close();
    Ok(json!({"id": id, "text": String::from_utf8_lossy(&out)}))
}

fn logs_server(dirs: &Dirs, data: &Value) -> Result<Value, String> {
    let id = string_field(data, "id")?;
    let service = data
        .get("service")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim()
        .to_string();
    let target = target(dirs, &id)?;
    let client = dial(dirs, &target)?;
    let sudo = target.privilege.mode == "sudo";
    let snippet = if service.is_empty() || service == "deploy" {
        "tail -n 120 /root/.easynet/logs/latest.log 2>/dev/null || echo 'no deploy log yet'"
            .to_string()
    } else {
        let unit = match service.as_str() {
            "xray" => "xray",
            "hysteria2" => "hysteria-server",
            "shadowsocks" => "shadowsocks-rust-server",
            "wireguard" => "awg-quick@wg0",
            "nginx" => "nginx",
            "fail2ban" => "fail2ban",
            other => other,
        };
        if unit.is_empty()
            || unit.len() > 64
            || !unit
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'@' | b'.' | b'_' | b'-'))
        {
            let _ = client.close();
            return Err(format!("invalid service name {service:?}"));
        }
        format!("journalctl -u {} -n 120 --no-pager", remote::quote(unit))
    };
    let out = client
        .output(&remote::as_root(sudo, &snippet))
        .map_err(|e| e.to_string())?;
    let _ = client.close();
    Ok(json!({"id": id, "text": String::from_utf8_lossy(&out)}))
}

fn fetch_profile(dirs: &Dirs, id: &str) -> Result<String, String> {
    let target = target(dirs, id)?;
    dirs.ensure_root().map_err(|e| e.to_string())?;
    let client = dial(dirs, &target)?;
    let result = fetch_profile_with(&client, dirs, &target);
    let _ = client.close();
    result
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
        state::write_private(&path, &out).map_err(|e| e.to_string())?;
        got.push(format);
    }
    if got.is_empty() {
        return Err(format!(
            "no client configs found in {web_root} on the server; has deploy completed?"
        ));
    }
    Ok(format!("fetched {} into {}", got.join(", "), dir.display()))
}

fn run_quiet(
    client: &Client,
    command: &str,
    stdin: Option<&[u8]>,
    what: &str,
    log: &mut Vec<u8>,
) -> Result<(), String> {
    let mut reader = stdin.map(|b| b as &[u8]);
    let mut err = Vec::new();
    let code = client
        .run(
            command,
            reader.as_mut().map(|r| r as &mut dyn std::io::Read),
            log,
            &mut err,
        )
        .map_err(|e| format!("{what}: {e}"))?;
    log.extend_from_slice(&err);
    if code != 0 {
        return Err(format!(
            "{what} failed (exit {code}): {}",
            String::from_utf8_lossy(&err).trim()
        ));
    }
    Ok(())
}

struct SinkWriter<'a>(&'a mut Vec<u8>);
impl std::io::Write for SinkWriter<'_> {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.0.extend_from_slice(buf);
        Ok(buf.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

fn deploy_server(dirs: &Dirs, data: &Value) -> Result<Value, String> {
    let id = string_field(data, "id")?;
    let env_path = string_field(data, "env_path")?;
    let profile_name = data
        .get("profile")
        .and_then(Value::as_str)
        .unwrap_or("compat")
        .to_string();
    if !deploy::valid_profile(&profile_name) {
        return Err("profile must be compat, balanced or strict".into());
    }
    let target = target(dirs, &id)?;
    let env = deploy::read_env(Path::new(&env_path)).map_err(|e| e.to_string())?;
    let root = match data
        .get("source")
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty())
    {
        Some(path) => PathBuf::from(path),
        None => deploy::find_source(Path::new(&dirs.root)).map_err(|e| e.to_string())?,
    };
    if fs::metadata(root.join("scripts").join("deploy.sh")).is_err() {
        return Err(format!(
            "{} does not contain scripts/deploy.sh",
            root.display()
        ));
    }
    let archive = deploy::bundle(&root).map_err(|e| e.to_string())?;
    let client = dial(dirs, &target)?;
    let preflight = client
        .output(&format!("sh -c {}", remote::quote(deploy::PREFLIGHT_CMD)))
        .map_err(|e| e.to_string())?;
    let findings = deploy::evaluate(&preflight);
    let mut log = Vec::new();
    for finding in &findings {
        log.extend_from_slice(
            format!(
                "{}\t{}\t{}\n",
                finding.status.to_uppercase(),
                finding.name,
                finding.detail
            )
            .as_bytes(),
        );
    }
    if deploy::blocking(&findings) {
        let _ = client.close();
        return Err("preflight failed; nothing was changed on the server".into());
    }
    log.extend_from_slice(
        format!(
            "plan: profile={profile_name} source={} rev={} bundle={}KB env={}\n",
            root.display(),
            deploy::revision(&root),
            archive.len() / 1024,
            env.keys().join(" ")
        )
        .as_bytes(),
    );
    let sudo = target.privilege.mode == "sudo";
    if let Err(error) = run_quiet(
        &client,
        &remote::as_root(sudo, &deploy::upload_scripts_cmd()),
        Some(&archive),
        "upload scripts",
        &mut log,
    ) {
        let _ = client.close();
        return Err(error);
    }
    let env_content = env.with_profile(&profile_name);
    if let Err(error) = run_quiet(
        &client,
        &remote::as_root(sudo, &deploy::upload_env_cmd()),
        Some(&env_content),
        "upload .env",
        &mut log,
    ) {
        let _ = client.close();
        return Err(error);
    }
    let mut out = Vec::new();
    let mut err = Vec::new();
    let code = match client.run(
        &remote::as_root(sudo, &deploy::run_deploy_cmd()),
        None,
        &mut SinkWriter(&mut out),
        &mut SinkWriter(&mut err),
    ) {
        Ok(code) => code,
        Err(error) => {
            let _ = client.close();
            return Err(format!("connection lost during deploy ({error})"));
        }
    };
    log.extend_from_slice(&out);
    log.extend_from_slice(&err);
    if code != 0 {
        let _ = client.close();
        return Err(format!("deploy.sh exited with {code}"));
    }
    let fetched = fetch_profile_with(&client, dirs, &target);
    let _ = client.close();
    let fetched = fetched?;
    log.extend_from_slice(format!("{fetched}\n").as_bytes());
    let mut value = servers_value(dirs)?;
    value["message"] = json!(fetched);
    value["log"] = json!(String::from_utf8_lossy(&log));
    Ok(value)
}

fn prepare_vpn(dirs: &Dirs, data: &Value) -> Result<Value, String> {
    let id = string_field(data, "id")?;
    let target = target(dirs, &id)?;
    let profile = Profile::new(dirs.profile(&target.id));
    if !profile.has(engine::Format::SingBox) {
        return Err(format!(
            "no sing-box config for {id}; run profile fetch first"
        ));
    }
    let source = fs::read(profile.path(engine::Format::SingBox)).map_err(|e| e.to_string())?;
    let config = engine::default_engine()
        .prepare(
            &source,
            Options {
                listen_port: 17890,
                mode: Mode::Tun,
            },
        )
        .map_err(|e| e.to_string())?;
    Ok(json!({"id": id, "config": String::from_utf8_lossy(&config)}))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unknown_method_returns_error_json() {
        let out = call_json("nope", "{}", "/tmp/easynet-mobile-test");
        let value: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(value["ok"], false);
        assert!(value["error"].as_str().unwrap().contains("unknown method"));
    }

    #[test]
    fn invalid_args_returns_error_json() {
        let out = call_json("servers.list", "not-json", "/tmp/easynet-mobile-test");
        let value: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(value["ok"], false);
        assert!(value["error"].as_str().unwrap().contains("invalid args"));
    }
}
