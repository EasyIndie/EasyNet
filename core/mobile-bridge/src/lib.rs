//! JSON-in/JSON-out bridge shared by the mobile hosts (Android JNI, iOS FFI).
//!
//! The Swift/Kotlin hosts and the shared NSH UI only speak one entry point:
//! `call_json(method, args_json, state_dir) -> {"ok":...}`.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use easynet_core::{
    backup,
    cloud::{self, CloudMeta, CreateRequest, Provider},
    deploy, dns,
    engine::{self, CustomRule, DnsConfig, Mode, Options, Profile, RoutingMode},
    geo,
    inventory::{self, InventoryError, Privilege, Ssh, Target},
    profiles,
    remote::{self, Auth, AuthMethod, Client, Endpoint, RemoteError, Trust},
    state::{self, Dirs},
    store::Store,
};
use serde_json::{Value, json};

/// Installs the platform master key used for local secret encryption at rest.
pub fn set_secret_key(key: &[u8]) -> bool {
    easynet_core::state::set_secret_key(key).is_ok()
}

pub fn call_json(method: &str, args: &str, state_dir: &str) -> String {
    let mut noop = |_: &str| {};
    call_json_with_events(method, args, state_dir, &mut noop)
}

/// Shared bridge entry point with a streaming log callback. Hosts use this
/// for `deploy.start` / `deploy.quick` so deployment output is forwarded live
/// while the final JSON response still contains the complete log.
pub fn call_json_with_events<F: FnMut(&str) + Send>(
    method: &str,
    args: &str,
    state_dir: &str,
    on_event: &mut F,
) -> String {
    let body = match handle_call(method, args, state_dir, on_event) {
        Ok(result) => json!({"ok": true, "result": result}),
        Err(error) => json!({"ok": false, "error": error}),
    };
    body.to_string()
}

fn handle_call(
    method: &str,
    args: &str,
    state_dir: &str,
    on_event: &mut (dyn FnMut(&str) + Send),
) -> Result<Value, String> {
    let data: Value = serde_json::from_str(args).map_err(|e| format!("invalid args: {e}"))?;
    let root = PathBuf::from(state_dir);
    let dirs = Dirs::resolve(root.to_str()).map_err(|e| e.to_string())?;
    match method {
        "state.migrate_secrets" => {
            let migrated =
                state::migrate_plaintext_secrets(&dirs.root).map_err(|e| e.to_string())?;
            Ok(json!({"migrated": migrated}))
        }
        "servers.list" => servers_value(&dirs),
        "server.add" => add_server(&dirs, &data),
        "server.remove" => remove_server(&dirs, &data),
        "server.probe" => probe_key(&dirs, &data),
        "server.trust" => trust_server(&dirs, &data),
        "server.check" => check_server(&dirs, &data),
        "server.restart" | "server.upgrade" => maintain(&dirs, &data, method),
        "server.status" => status_server(&dirs, &data),
        "server.traffic" => traffic_server(&dirs, &data),
        "server.logs" => logs_server(&dirs, &data),
        "server.verify" => verify_server(&dirs, &data),
        "profile.fetch" => {
            let id = string_field(&data, "id")?;
            let message = fetch_profile(&dirs, &id)?;
            let mut value = servers_value(&dirs)?;
            value["message"] = json!(message);
            Ok(value)
        }
        "routing.set" => routing_set(&dirs, &data),
        "routing.status" => routing_status(&dirs, &data),
        "routing.enable" => routing_enable(&dirs, &data),
        "routing.set_rules" => routing_set_rules(&dirs, &data),
        "routing.set_dns" => routing_set_dns(&dirs, &data),
        "subscription.server_links" => subscription_server_links(&dirs, &data),
        "profiles.list" => profiles_list(&dirs),
        "profiles.import" => profiles_import(&dirs, &data),
        "profiles.refresh" => profiles_refresh(&dirs, &data),
        "profiles.select_node" => profiles_select_node(&dirs, &data),
        "profiles.test_latency" => profiles_test_latency(&dirs, &data),
        "profiles.delete" => profiles_delete(&dirs, &data),
        "profiles.export" => profiles_export(&dirs, &data),
        "deploy.start" => deploy_server(&dirs, &data, on_event),
        "deploy.quick" => deploy_quick(&dirs, &data, on_event),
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
            state::write_secret(
                &ssh_dir.join("id_ed25519"),
                format!("{trimmed}\n").as_bytes(),
            )
            .map_err(|e| e.to_string())?;
            Ok(json!({"message": "SSH 私钥已保存（仅本机，mode 600）"}))
        }
        "ssh.remove_key" => {
            let ssh_dir = dirs.root.join("ssh");
            let mut removed = 0usize;
            for name in ["id_ed25519", "id_ecdsa", "id_rsa", "id_ed25519.pub"] {
                if fs::remove_file(ssh_dir.join(name)).is_ok() {
                    removed += 1;
                }
            }
            Ok(json!({"message": format!("已删除 {removed} 个应用 SSH 密钥文件")}))
        }
        "ssh.generate_key" => {
            let ssh_dir = dirs.root.join("ssh");
            let private_path = ssh_dir.join("id_ed25519");
            let public_path = ssh_dir.join("id_ed25519.pub");
            if private_path.is_file() {
                if let Ok(public) = fs::read_to_string(&public_path) {
                    let public = public.trim().to_string();
                    if !public.is_empty() {
                        return Ok(json!({
                            "configured": true,
                            "generated": false,
                            "public_key": public,
                            "message": "SSH 密钥已存在（仅本机保存）"
                        }));
                    }
                }
                return Err(
                    "已配置自定义 SSH 私钥但没有对应公钥文件；请在高级设置填写 SSH 公钥或重新导入密钥"
                        .into(),
                );
            }
            let public = easynet_core::sshkey::generate_ed25519(&dirs.root)?;
            Ok(json!({
                "configured": true,
                "generated": true,
                "public_key": public,
                "message": "已生成 SSH 密钥（仅本机保存，mode 600）"
            }))
        }
        "cloud.accounts" => cloud_accounts(&dirs),
        "cloud.status" => cloud_status(&dirs, &data),
        "cloud.auth" => cloud_auth(&dirs, &data),
        "cloud.logout" => cloud_logout(&dirs, &data),
        "cloud.plans" => cloud_plans(&dirs, &data),
        "cloud.regions" => cloud_regions(&dirs, &data),
        "cloud.os" => cloud_os(&dirs, &data),
        "cloud.instances" => cloud_instances(&dirs, &data),
        "cloud.managed" => cloud_managed(&dirs, &data),
        "cloud.create" => cloud_create(&dirs, &data),
        "cloud.destroy" => cloud_destroy(&dirs, &data),
        "cloud.traffic" => {
            let id = string_field(&data, "id")?;
            let meta = cloud::load_meta(&dirs, &id)
                .map_err(|e| e.to_string())?
                .ok_or("missing managed instance")?;
            let (_, _, provider) = cloud_provider(
                &dirs,
                &json!({"account":meta.account_id,"provider":meta.provider}),
            )?;
            let instance = provider
                .get_instance(&meta.instance_id)
                .map_err(|e| e.to_string())?
                .ok_or("instance missing")?;
            if instance.id != meta.instance_id
                || instance.label != meta.label
                || meta.server != id
                || instance.main_ip != meta.host
            {
                return Err("instance identity mismatch".into());
            }
            Ok(json!({"days":provider.traffic(&meta.instance_id).map_err(|e|e.to_string())?}))
        }
        "backup.import" => {
            require_confirm(&data)?;
            let m = backup::portable_import(
                &dirs,
                data["document"].as_str().ok_or("missing backup")?,
                data["key"].as_str().ok_or("missing key")?,
            )
            .map_err(|e| e.to_string())?;
            Ok(json!({"server":m.server,"archive":m.archive}))
        }
        "backup.export" => {
            require_confirm(&data)?;
            let text = backup::portable_export(
                &dirs,
                &string_field(&data, "id")?,
                &string_field(&data, "archive")?,
                bool_field(&data, "key_only", false),
            )
            .map_err(|e| e.to_string())?;
            Ok(json!({"text":text}))
        }
        "profile.hysteria" => {
            require_confirm(&data)?;
            let id = string_field(&data, "id")?;
            if !inventory::valid_id(&id) {
                return Err("invalid id".into());
            }
            let raw = state::read_secret(&dirs.profile(&id).join("singbox"))
                .map_err(|e| e.to_string())?;
            Ok(json!({"text":easynet_core::operations::hysteria_yaml(&raw)?}))
        }
        "billing.fetch" => billing_fetch(&dirs, &data),
        "backup.readiness" => {
            let id = string_field(&data, "id")?;
            let meta = cloud::load_meta(&dirs, &id).map_err(|e| e.to_string())?;
            let verified = backup::latest_verified(&dirs, &id)
                .ok()
                .filter(|m| m.version == 2 && meta.as_ref().is_some_and(|v| v.host == m.host));
            Ok(json!({"archive":verified.map(|m|m.archive)}))
        }
        "backup.list" => backup_list(&dirs, &data),
        "backup.create" => backup_create(&dirs, &data),
        "backup.restore" => backup_restore(&dirs, &data),
        "dns.status" => dns_status(&dirs, &data),
        "dns.auth" => dns_auth(&dirs, &data),
        "dns.logout" => dns_logout(&dirs, &data),
        "dns.records" => dns_records(&dirs, &data),
        "dns.set" => dns_set(&dirs, &data),
        "dns.oauth_begin" => dns_oauth_begin(&data),
        "dns.oauth_cancel" => dns_oauth_cancel(),
        "dns.oauth_complete" => dns_oauth_complete(&dirs, &data),
        "dns.oauth_exchange" => dns_oauth_exchange(&dirs, &data),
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

fn access_domains_path(dirs: &Dirs) -> PathBuf {
    dirs.root.join("access-domains.json")
}

fn read_access_domains(dirs: &Dirs) -> BTreeMap<String, String> {
    let Ok(store) = Store::open(dirs) else {
        return BTreeMap::new();
    };
    let _ = store
        .import_legacy::<BTreeMap<String, String>>("access-domains", &access_domains_path(dirs));
    store
        .get("access-domains")
        .ok()
        .flatten()
        .unwrap_or_default()
}

fn write_access_domains(dirs: &Dirs, domains: &BTreeMap<String, String>) -> Result<(), String> {
    let store = Store::open(dirs).map_err(|e| e.to_string())?;
    store
        .put("access-domains", domains)
        .map_err(|e| e.to_string())
}

fn routing_modes_path(dirs: &Dirs) -> PathBuf {
    dirs.root.join("routing-modes.json")
}

fn read_routing_modes(dirs: &Dirs) -> BTreeMap<String, String> {
    let Ok(store) = Store::open(dirs) else {
        return BTreeMap::new();
    };
    let _ =
        store.import_legacy::<BTreeMap<String, String>>("routing-modes", &routing_modes_path(dirs));
    store
        .get("routing-modes")
        .ok()
        .flatten()
        .unwrap_or_default()
}

fn write_routing_modes(dirs: &Dirs, modes: &BTreeMap<String, String>) -> Result<(), String> {
    let store = Store::open(dirs).map_err(|e| e.to_string())?;
    store.put("routing-modes", modes).map_err(|e| e.to_string())
}

fn routing_mode_from(modes: &BTreeMap<String, String>, id: &str) -> RoutingMode {
    modes
        .get(id)
        .and_then(|value| RoutingMode::parse(value))
        .unwrap_or_default()
}

fn routing_mode_for(dirs: &Dirs, id: &str) -> RoutingMode {
    routing_mode_from(&read_routing_modes(dirs), id)
}

fn routing_rules_path(dirs: &Dirs) -> PathBuf {
    dirs.root.join("routing-rules.json")
}

fn custom_rules_path(dirs: &Dirs) -> PathBuf {
    dirs.root.join("routing-custom-rules.json")
}

fn read_custom_rules(dirs: &Dirs) -> BTreeMap<String, Vec<CustomRule>> {
    let Ok(store) = Store::open(dirs) else {
        return BTreeMap::new();
    };
    let _ = store.import_legacy::<BTreeMap<String, Vec<CustomRule>>>(
        "routing-custom-rules",
        &custom_rules_path(dirs),
    );
    store
        .get("routing-custom-rules")
        .ok()
        .flatten()
        .unwrap_or_default()
}

fn routing_dns_path(dirs: &Dirs) -> PathBuf {
    dirs.root.join("routing-dns.json")
}

fn read_routing_dns(dirs: &Dirs) -> BTreeMap<String, Value> {
    let Ok(store) = Store::open(dirs) else {
        return BTreeMap::new();
    };
    let _ = store.import_legacy::<BTreeMap<String, Value>>("routing-dns", &routing_dns_path(dirs));
    store.get("routing-dns").ok().flatten().unwrap_or_default()
}

fn dns_config_from_value(value: Option<&Value>) -> DnsConfig {
    let Some(object) = value.and_then(Value::as_object) else {
        return DnsConfig::default();
    };
    let mode = object.get("mode").and_then(Value::as_str).unwrap_or("auto");
    let remote_url = object
        .get("remote_url")
        .and_then(Value::as_str)
        .unwrap_or("");
    DnsConfig::parse(mode, remote_url).unwrap_or_default()
}

fn read_routing_rules(dirs: &Dirs) -> BTreeMap<String, String> {
    let Ok(store) = Store::open(dirs) else {
        return BTreeMap::new();
    };
    let _ =
        store.import_legacy::<BTreeMap<String, String>>("routing-rules", &routing_rules_path(dirs));
    store
        .get("routing-rules")
        .ok()
        .flatten()
        .unwrap_or_default()
}

fn record_routing_rules(dirs: &Dirs, id: &str, published: bool) -> Result<(), String> {
    let mut store = Store::open(dirs).map_err(|e| e.to_string())?;
    store
        .import_legacy::<BTreeMap<String, String>>("routing-rules", &routing_rules_path(dirs))
        .map_err(|e| e.to_string())?;
    store
        .update::<BTreeMap<String, String>, ()>("routing-rules", |current| {
            let mut rules = current.unwrap_or_default();
            rules.insert(
                id.to_string(),
                if published { "published" } else { "missing" }.to_string(),
            );
            Ok((rules, ()))
        })
        .map_err(|e| e.to_string())
}

fn forget_routing_state(dirs: &Dirs, id: &str) {
    let Ok(mut store) = Store::open(dirs) else {
        return;
    };
    let _ =
        store.import_legacy::<BTreeMap<String, String>>("routing-modes", &routing_modes_path(dirs));
    let _ = store.update::<BTreeMap<String, String>, ()>("routing-modes", |current| {
        let mut modes = current.unwrap_or_default();
        modes.remove(id);
        Ok((modes, ()))
    });
    let _ =
        store.import_legacy::<BTreeMap<String, String>>("routing-rules", &routing_rules_path(dirs));
    let _ = store.update::<BTreeMap<String, String>, ()>("routing-rules", |current| {
        let mut rules = current.unwrap_or_default();
        rules.remove(id);
        Ok((rules, ()))
    });
    let _ = store.import_legacy::<BTreeMap<String, Vec<CustomRule>>>(
        "routing-custom-rules",
        &custom_rules_path(dirs),
    );
    let _ =
        store.update::<BTreeMap<String, Vec<CustomRule>>, ()>("routing-custom-rules", |current| {
            let mut rules = current.unwrap_or_default();
            rules.remove(id);
            Ok((rules, ()))
        });
    let _ = store.import_legacy::<BTreeMap<String, Value>>("routing-dns", &routing_dns_path(dirs));
    let _ = store.update::<BTreeMap<String, Value>, ()>("routing-dns", |current| {
        let mut dns = current.unwrap_or_default();
        dns.remove(id);
        Ok((dns, ()))
    });
    let _ = std::fs::remove_dir_all(dirs.root.join("rules").join(id));
}

fn record_access_domain(dirs: &Dirs, id: &str, domain: &str) -> Result<(), String> {
    let domain = domain.trim();
    if domain.is_empty() {
        return Ok(());
    }
    let mut store = Store::open(dirs).map_err(|e| e.to_string())?;
    store
        .import_legacy::<BTreeMap<String, String>>("access-domains", &access_domains_path(dirs))
        .map_err(|e| e.to_string())?;
    store
        .update::<BTreeMap<String, String>, ()>("access-domains", |current| {
            let mut domains = current.unwrap_or_default();
            domains.insert(id.to_string(), domain.to_string());
            Ok((domains, ()))
        })
        .map_err(|e| e.to_string())
}

fn forget_access_domain(dirs: &Dirs, id: &str) {
    let Ok(mut store) = Store::open(dirs) else {
        return;
    };
    let _ = store
        .import_legacy::<BTreeMap<String, String>>("access-domains", &access_domains_path(dirs));
    let _ = store.update::<BTreeMap<String, String>, ()>("access-domains", |current| {
        let mut domains = current.unwrap_or_default();
        domains.remove(id);
        Ok((domains, ()))
    });
}

fn server_dns_bindings_path(dirs: &Dirs) -> PathBuf {
    dirs.root.join("accounts").join("server-dns.json")
}

fn read_server_dns_bindings(dirs: &Dirs) -> BTreeMap<String, String> {
    let Ok(store) = Store::open(dirs) else {
        return BTreeMap::new();
    };
    let _ = store
        .import_legacy::<BTreeMap<String, String>>("server-dns", &server_dns_bindings_path(dirs));
    store.get("server-dns").ok().flatten().unwrap_or_default()
}

fn update_server_dns_bindings(dirs: &Dirs, action: impl FnOnce(&mut BTreeMap<String, String>)) {
    let Ok(mut store) = Store::open(dirs) else {
        return;
    };
    let _ = store
        .import_legacy::<BTreeMap<String, String>>("server-dns", &server_dns_bindings_path(dirs));
    let _ = store.update::<BTreeMap<String, String>, ()>("server-dns", |current| {
        let mut bindings = current.unwrap_or_default();
        action(&mut bindings);
        Ok((bindings, ()))
    });
}

fn record_server_dns_account(dirs: &Dirs, id: &str, account: &str) {
    update_server_dns_bindings(dirs, |bindings| {
        bindings.insert(id.to_string(), account.to_string());
    });
}

fn forget_server_dns_account(dirs: &Dirs, id: &str) {
    update_server_dns_bindings(dirs, |bindings| {
        bindings.remove(id);
    });
}

fn clear_server_dns_account(dirs: &Dirs, account: &str) {
    update_server_dns_bindings(dirs, |bindings| {
        bindings.retain(|_, value| value != account);
    });
}

fn server_dns_account(dirs: &Dirs, id: &str) -> Option<String> {
    read_server_dns_bindings(dirs).get(id).cloned()
}

fn hostname_like(value: &str) -> Option<String> {
    let text = value.trim();
    if text.is_empty()
        || text.parse::<std::net::IpAddr>().is_ok()
        || !text.contains('.')
        || text
            .bytes()
            .any(|b| !(b.is_ascii_alphanumeric() || b == b'.' || b == b'-'))
    {
        return None;
    }
    Some(text.to_string())
}

fn domain_from_profile(dirs: &Dirs, id: &str) -> Option<String> {
    let bytes = state::read_secret(&dirs.profile(id).join("singbox")).ok()?;
    let text = String::from_utf8(bytes).ok()?;
    let config: Value = serde_json::from_str(&text).ok()?;
    let outbounds = config.get("outbounds")?.as_array()?;
    for outbound in outbounds {
        if let Some(server) = outbound.get("server").and_then(Value::as_str)
            && let Some(host) = hostname_like(server)
        {
            return Some(host);
        }
    }
    for outbound in outbounds {
        if let Some(sni) = outbound
            .get("tls")
            .and_then(|tls| tls.get("server_name"))
            .and_then(Value::as_str)
            && let Some(host) = hostname_like(sni)
        {
            return Some(host);
        }
    }
    None
}

fn servers_value(dirs: &Dirs) -> Result<Value, String> {
    let snapshot = desktop_dirs(dirs)?;
    let mut domains = read_access_domains(dirs);
    let mut changed = false;
    let mut servers = Vec::new();
    let hosts: Vec<String> = snapshot
        .targets
        .iter()
        .map(|target| target.ssh.host.clone())
        .collect();
    let locations = geo::lookup_hosts(dirs, &hosts);
    let routing_modes = read_routing_modes(dirs);
    let routing_rules = read_routing_rules(dirs);
    let custom_rules = read_custom_rules(dirs);
    let routing_dns = read_routing_dns(dirs);
    for target in &snapshot.targets {
        let profile = Profile::new(dirs.profile(&target.id));
        let mut domain = domains.get(&target.id).cloned();
        if domain.is_none()
            && let Some(found) = domain_from_profile(dirs, &target.id)
        {
            domains.insert(target.id.clone(), found.clone());
            changed = true;
            domain = Some(found);
        }
        let provider = cloud::load_meta(dirs, &target.id)
            .ok()
            .flatten()
            .map(|meta| meta.provider)
            .unwrap_or_else(|| "manual".to_string());
        let location = locations.get(&target.ssh.host);
        let dns_config = dns_config_from_value(routing_dns.get(&target.id));
        servers.push(json!({
            "id": target.id,
            "host": target.ssh.host,
            "port": target.ssh.port,
            "user": target.ssh.user,
            "profile_fetched": profile.has(engine::Format::SingBox),
            "domain": domain,
            "provider": provider,
            "dns_account": server_dns_account(dirs, &target.id),
            "routing_mode": routing_mode_from(&routing_modes, &target.id).as_str(),
            "routing_rules": routing_rules.get(&target.id).cloned().unwrap_or_default(),
            "custom_rules": custom_rules.get(&target.id).cloned().unwrap_or_default(),
            "dns_mode": dns_config.mode.as_str(),
            "dns_remote_url": dns_config.remote_url,
            "country_code": location.map(|item| item.country_code.clone()).unwrap_or_default(),
            "country": location.map(|item| item.country.clone()).unwrap_or_default(),
        }));
    }
    if changed {
        let _ = write_access_domains(dirs, &domains);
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
    forget_access_domain(dirs, &id);
    forget_server_dns_account(dirs, &id);
    forget_routing_state(dirs, &id);
    servers_value(dirs)
}

fn mobile_auth(dirs: &Dirs) -> Auth {
    let mut methods = Vec::new();
    let ssh_dir = dirs.root.join("ssh");
    for name in ["id_ed25519", "id_ecdsa", "id_rsa"] {
        let path = ssh_dir.join(name);
        if let Ok(bytes) = state::read_secret(&path)
            && let Ok(key) = String::from_utf8(bytes)
        {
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
    let ep = endpoint(target);
    let mut last_error: Option<RemoteError> = None;
    for attempt in 0..3 {
        match remote::dial(&ep, &trust, &auth) {
            Ok(client) => return Ok(client),
            Err(error) if matches!(error, RemoteError::Untrusted | RemoteError::HostKeyChanged) => {
                return Err(error.to_string());
            }
            Err(error) => {
                let text = error.to_string();
                let lower = text.to_ascii_lowercase();
                let retryable = !lower.contains("authentication failed")
                    && !lower.contains("no ssh credentials")
                    && !lower.contains("host key")
                    && !lower.contains("not trusted");
                if !retryable || attempt == 2 {
                    last_error = Some(error);
                    break;
                }
                last_error = Some(error);
                std::thread::sleep(std::time::Duration::from_millis(700 * (attempt as u64 + 1)));
            }
        }
    }
    let error = last_error.unwrap_or_else(|| RemoteError::message("SSH connection failed"));
    if auth.methods.is_empty() {
        Err(format!(
            "{error}; import an SSH private key into the app first"
        ))
    } else if !auth.hint.is_empty() {
        Err(format!("{error} ({})", auth.hint))
    } else {
        Err(error.to_string())
    }
}

fn server_reachability(dirs: &Dirs, id: &str) -> Result<Value, String> {
    let target = target(dirs, id)?;
    let ep = endpoint(&target);
    let key = remote::fetch_host_key_timeout(&ep, std::time::Duration::from_secs(4)).map_err(
        |error| {
            format!(
                "服务器 {id} 当前无法连接（实例可能已销毁、网络不可达或 SSH 端口不可用）：{error}"
            )
        },
    )?;
    let trust = Trust::new(dirs.known_hosts());
    match trust.check(&ep, &key) {
        Ok(()) => Ok(json!({
            "id": id,
            "reachable": true,
            "address": ep.addr(),
            "fingerprint": key.fingerprint,
        })),
        Err(RemoteError::HostKeyChanged) => Err(format!(
            "服务器 {id} 主机密钥已变化，可能已更换实例；请重新探测并确认主机密钥"
        )),
        Err(RemoteError::Untrusted) => Err(format!(
            "服务器 {id} 的主机密钥尚未信任；请先探测主机密钥并信任"
        )),
        Err(error) => Err(error.to_string()),
    }
}

fn verify_server(dirs: &Dirs, data: &Value) -> Result<Value, String> {
    let id = string_field(data, "id")?;
    server_reachability(dirs, &id)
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
    let replace = bool_field(data, "replace", false);
    if replace {
        let Some(meta) = cloud::load_meta(dirs, &id).map_err(|e| e.to_string())? else {
            return Err(
                "refusing to replace host key: server is not a managed EasyNet cloud instance"
                    .into(),
            );
        };
        if meta.host != target.ssh.host {
            return Err("refusing to replace host key: host does not match cloud metadata".into());
        }
    }
    let trust = Trust::new(dirs.known_hosts());
    match trust.check(&ep, &key) {
        Ok(()) => {
            return Ok(
                json!({"message": format!("{id} is already trusted"), "servers": servers_value(dirs)?["servers"].clone()}),
            );
        }
        Err(RemoteError::HostKeyChanged) => {
            if !replace {
                return Err(
                    "HOST KEY CHANGED: the server key differs from the trusted one; refusing to connect"
                        .into(),
                );
            }
        }
        Err(RemoteError::Untrusted) => {}
        Err(error) => return Err(error.to_string()),
    }
    dirs.ensure_root().map_err(|e| e.to_string())?;
    if replace {
        trust.replace(&ep, &key).map_err(|e| e.to_string())?;
    } else {
        trust.add(&ep, &key).map_err(|e| e.to_string())?;
    }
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
    Ok(
        json!({"id": id, "text": easynet_core::operations::redact_logs(&String::from_utf8_lossy(&out))}),
    )
}

fn maintain(dirs: &Dirs, data: &Value, method: &str) -> Result<Value, String> {
    require_confirm(data)?;
    let id = string_field(data, "id")?;
    let command = if method == "server.upgrade" {
        easynet_core::operations::upgrade_command(
            &string_field(data, "tag")?,
            &string_field(data, "sha256")?,
        )?
    } else {
        format!(
            "{} && {}",
            deploy::easynet_cmd(&["restart", "all"]),
            deploy::easynet_cmd(&["status"])
        )
    };
    let target = target(dirs, &id)?;
    let client = dial(dirs, &target)?;
    let mut stdout = Vec::new();
    let mut stderr = Vec::new();
    let code = client
        .run(
            &remote::as_root(target.privilege.mode == "sudo", &command),
            None,
            &mut stdout,
            &mut stderr,
        )
        .map_err(|e| easynet_core::operations::redact_logs(&e.to_string()))?;
    let _ = client.close();
    let mut combined = String::from_utf8_lossy(&stdout).to_string();
    let err_text = String::from_utf8_lossy(&stderr);
    if !err_text.is_empty() {
        if !combined.is_empty() && !combined.ends_with('\n') {
            combined.push('\n');
        }
        combined.push_str(&err_text);
    }
    let text = easynet_core::operations::redact_logs(&combined);
    if code != 0 {
        return Err(if text.trim().is_empty() {
            format!("{method} exited with {code}")
        } else {
            text
        });
    }
    Ok(json!({"id":id,"text":text}))
}

fn traffic_server(dirs: &Dirs, data: &Value) -> Result<Value, String> {
    let id = string_field(data, "id")?;
    let target = target(dirs, &id)?;
    if let Ok(Some(meta)) = cloud::load_meta(dirs, &id)
        && meta.server == id
        && let Ok((_, _, provider)) = cloud_provider(
            dirs,
            &json!({"account": meta.account_id, "provider": meta.provider}),
        )
        && let Ok(Some(instance)) = provider.get_instance(&meta.instance_id)
        && instance.id == meta.instance_id
        && instance.label == meta.label
        && instance.main_ip == meta.host
    {
        let days = provider
            .traffic(&meta.instance_id)
            .map_err(|e| e.to_string())?;
        return Ok(json!({"id": id, "source": "provider", "days": days}));
    }
    let client = dial(dirs, &target)?;
    let sudo = target.privilege.mode == "sudo";
    let out = client
        .output(&remote::as_root(sudo, &deploy::easynet_cmd(&["traffic"])))
        .map_err(|e| e.to_string())?;
    let _ = client.close();
    let parsed = easynet_core::operations::parse_shell_traffic(&String::from_utf8_lossy(&out))?;
    Ok(json!({
        "id": id,
        "source": "server",
        "interface": parsed.interface,
        "rx_bytes": parsed.rx_bytes,
        "tx_bytes": parsed.tx_bytes,
        "uptime_seconds": parsed.uptime_seconds,
    }))
}

fn logs_server(dirs: &Dirs, data: &Value) -> Result<Value, String> {
    let id = string_field(data, "id")?;
    let service = data
        .get("service")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim()
        .to_string();
    let snippet = if service.is_empty() || matches!(service.as_str(), "deploy" | "deploy-log") {
        format!(
            "{} 2>/dev/null || echo 'no deploy log yet'",
            easynet_core::operations::log_snapshot(Some("deploy"))?
        )
    } else {
        easynet_core::operations::log_snapshot(Some(&service))?
    };
    let target = target(dirs, &id)?;
    let client = dial(dirs, &target)?;
    let sudo = target.privilege.mode == "sudo";
    let out = client
        .output(&remote::as_root(sudo, &snippet))
        .map_err(|e| e.to_string())?;
    let _ = client.close();
    Ok(
        json!({"id": id, "text": easynet_core::operations::redact_logs(&String::from_utf8_lossy(&out))}),
    )
}

fn subscription_server_links(dirs: &Dirs, data: &Value) -> Result<Value, String> {
    let id = string_field(data, "id")?;
    let _ = server_reachability(dirs, &id)?;
    let target = target(dirs, &id)?;
    let client = dial(dirs, &target)?;
    let sudo = target.privilege.mode == "sudo";
    let command = remote::as_root(sudo, &deploy::subscription_links_cmd());
    let output = client.output(&command);
    let _ = client.close();
    let output = output.map_err(|e| e.to_string())?;
    let links = profiles::parse_server_links(&String::from_utf8_lossy(&output))?;
    Ok(json!({"id": id, "links": links}))
}

fn fetch_profile(dirs: &Dirs, id: &str) -> Result<String, String> {
    let target = target(dirs, id)?;
    dirs.ensure_root().map_err(|e| e.to_string())?;
    let client = dial(dirs, &target)?;
    let result = fetch_profile_with(&client, dirs, &target);
    let _ = client.close();
    result
}

fn remote_env_web_root(client: &Client, sudo: bool) -> Result<String, String> {
    let output = client
        .output(&remote::as_root(
            sudo,
            &format!("cat {}/.env 2>/dev/null || true", deploy::INSTALL_DIR),
        ))
        .map_err(|e| e.to_string())?;
    let env = deploy::parse_env(&output);
    Ok(env.web_root())
}

fn remote_rules_published(client: &Client, sudo: bool, web_root: &str) -> Result<bool, String> {
    let manifest = format!("{}/rules/manifest.json", web_root.trim_end_matches('/'));
    let script = format!(
        "if [ -s {} ]; then printf published; else printf missing; fi",
        deploy::shell_quote(&manifest)
    );
    let output = client
        .output(&remote::as_root(sudo, &script))
        .map_err(|e| e.to_string())?;
    Ok(String::from_utf8_lossy(&output).trim() == "published")
}

fn fetch_profile_with(client: &Client, dirs: &Dirs, target: &Target) -> Result<String, String> {
    let sudo = target.privilege.mode == "sudo";
    let output = client
        .output(&remote::as_root(
            sudo,
            &format!("cat {}/.env 2>/dev/null || true", deploy::INSTALL_DIR),
        ))
        .map_err(|e| e.to_string())?;
    let env = deploy::parse_env(&output);
    let web_root = env.web_root();
    let domain = env.get("EASYNET_DOMAIN").trim().to_string();
    if !domain.is_empty() {
        let _ = record_access_domain(dirs, &target.id, &domain);
    }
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
    if let Ok(published) = remote_rules_published(client, sudo, &web_root) {
        let _ = record_routing_rules(dirs, &target.id, published);
    }
    Ok(format!("fetched {} into {}", got.join(", "), dir.display()))
}

fn routing_set(dirs: &Dirs, data: &Value) -> Result<Value, String> {
    let id = string_field(data, "id")?;
    let mode_raw = string_field(data, "mode")?;
    let mode = RoutingMode::parse(&mode_raw)
        .ok_or_else(|| "routing mode must be smart, global or direct".to_string())?;
    let _ = target(dirs, &id)?;
    let mut modes = read_routing_modes(dirs);
    modes.insert(id.clone(), mode.as_str().to_string());
    write_routing_modes(dirs, &modes)?;
    let mut value = servers_value(dirs)?;
    value["id"] = json!(id);
    value["routing_mode"] = json!(mode.as_str());
    value["message"] = json!(format!("分流模式已保存为 {}", mode.as_str()));
    Ok(value)
}

fn routing_set_rules(dirs: &Dirs, data: &Value) -> Result<Value, String> {
    let id = string_field(data, "id")?;
    let _ = target(dirs, &id)?;
    let items = data
        .get("rules")
        .and_then(Value::as_array)
        .ok_or_else(|| "rules must be an array".to_string())?;
    if items.len() > 50 {
        return Err("自定义规则最多 50 条".into());
    }
    let mut rules = Vec::with_capacity(items.len());
    for item in items {
        let kind = item
            .get("kind")
            .and_then(Value::as_str)
            .ok_or_else(|| "规则缺少 kind".to_string())?;
        let value = item
            .get("value")
            .and_then(Value::as_str)
            .ok_or_else(|| "规则缺少 value".to_string())?;
        let action = item
            .get("action")
            .and_then(Value::as_str)
            .ok_or_else(|| "规则缺少 action".to_string())?;
        rules.push(CustomRule::parse(kind, value, action)?);
    }
    let mut store = Store::open(dirs).map_err(|e| e.to_string())?;
    store
        .import_legacy::<BTreeMap<String, Vec<CustomRule>>>(
            "routing-custom-rules",
            &custom_rules_path(dirs),
        )
        .map_err(|e| e.to_string())?;
    store
        .update::<BTreeMap<String, Vec<CustomRule>>, ()>("routing-custom-rules", |current| {
            let mut map = current.unwrap_or_default();
            if rules.is_empty() {
                map.remove(&id);
            } else {
                map.insert(id.clone(), rules.clone());
            }
            Ok((map, ()))
        })
        .map_err(|e| e.to_string())?;
    let mut value = servers_value(dirs)?;
    value["id"] = json!(id);
    value["custom_rules"] = json!(rules);
    value["message"] = json!("自定义分流规则已保存（仅本机生效，不修改服务端规则集）");
    Ok(value)
}

fn routing_set_dns(dirs: &Dirs, data: &Value) -> Result<Value, String> {
    let id = string_field(data, "id")?;
    let _ = target(dirs, &id)?;
    let mode = string_field(data, "mode")?;
    let remote_url = optional_string(data, "remote_url").unwrap_or_default();
    let config = DnsConfig::parse(&mode, &remote_url)?;
    let mut store = Store::open(dirs).map_err(|e| e.to_string())?;
    store
        .import_legacy::<BTreeMap<String, Value>>("routing-dns", &routing_dns_path(dirs))
        .map_err(|e| e.to_string())?;
    store
        .update::<BTreeMap<String, Value>, ()>("routing-dns", |current| {
            let mut map = current.unwrap_or_default();
            map.insert(
                id.clone(),
                json!({"mode": config.mode.as_str(), "remote_url": config.remote_url}),
            );
            Ok((map, ()))
        })
        .map_err(|e| e.to_string())?;
    let mut value = servers_value(dirs)?;
    value["id"] = json!(id);
    value["dns_mode"] = json!(config.mode.as_str());
    value["dns_remote_url"] = json!(config.remote_url);
    value["message"] = json!("DNS 设置已保存");
    Ok(value)
}

fn routing_status(dirs: &Dirs, data: &Value) -> Result<Value, String> {
    let id = string_field(data, "id")?;
    let target = target(dirs, &id)?;
    let client = dial(dirs, &target)?;
    let sudo = target.privilege.mode == "sudo";
    let web_root = remote_env_web_root(&client, sudo)?;
    let published = remote_rules_published(&client, sudo, &web_root)?;
    let _ = client.close();
    record_routing_rules(dirs, &id, published)?;
    let mut value = servers_value(dirs)?;
    value["id"] = json!(id);
    value["rules_published"] = json!(published);
    value["message"] = json!(if published {
        "分流规则集已发布"
    } else {
        "分流规则集尚未发布"
    });
    Ok(value)
}

fn routing_enable(dirs: &Dirs, data: &Value) -> Result<Value, String> {
    let id = string_field(data, "id")?;
    let target = target(dirs, &id)?;
    let client = dial(dirs, &target)?;
    let sudo = target.privilege.mode == "sudo";
    let mut out = Vec::new();
    let mut err = Vec::new();
    let code = client
        .run(
            &remote::as_root(sudo, &deploy::easynet_cmd(&["rules"])),
            None,
            &mut out,
            &mut err,
        )
        .map_err(|e| e.to_string())?;
    if code != 0 {
        let _ = client.close();
        let detail = String::from_utf8_lossy(&err);
        let tail: String = detail
            .trim()
            .chars()
            .rev()
            .take(600)
            .collect::<String>()
            .chars()
            .rev()
            .collect();
        return Err(format!("构建分流规则集失败（exit {code}）：{tail}"));
    }
    let web_root = remote_env_web_root(&client, sudo)?;
    let published = remote_rules_published(&client, sudo, &web_root)?;
    if !published {
        let _ = client.close();
        return Err("构建完成但未找到 rules/manifest.json".into());
    }
    record_routing_rules(dirs, &id, true)?;
    let fetch_message = fetch_profile_with(&client, dirs, &target)?;
    let _ = client.close();
    let mut value = servers_value(dirs)?;
    value["id"] = json!(id);
    value["rules_published"] = json!(true);
    value["message"] = json!(format!(
        "分流规则集已构建，客户端配置已刷新（{fetch_message}）"
    ));
    Ok(value)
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

fn deploy_server(
    dirs: &Dirs,
    data: &Value,
    on_event: &mut (dyn FnMut(&str) + Send),
) -> Result<Value, String> {
    let env_path = string_field(data, "env_path")?;
    let env = deploy::read_env(Path::new(&env_path)).map_err(|e| e.to_string())?;
    deploy_with_env(dirs, data, env, on_event)
}

fn deploy_quick(
    dirs: &Dirs,
    data: &Value,
    on_event: &mut (dyn FnMut(&str) + Send),
) -> Result<Value, String> {
    let domain = string_field(data, "domain")?;
    let profile_name =
        optional_string(data, "profile").unwrap_or_else(|| deploy::DEFAULT_PROFILE.into());
    let env = deploy::quick_env(&domain, &profile_name).map_err(|e| e.to_string())?;
    let env = if optional_string(data, "profile").is_none() {
        deploy::parse_env(format!("EASYNET_DOMAIN={}\n", env.get("EASYNET_DOMAIN")).as_bytes())
    } else {
        env
    };
    deploy_with_env(dirs, data, env, on_event)
}

struct SharedLog<'a> {
    log: std::sync::Mutex<&'a mut Vec<u8>>,
    on_event: std::sync::Mutex<&'a mut (dyn FnMut(&str) + Send)>,
}

struct StreamWriter<'a>(std::sync::Arc<SharedLog<'a>>);

impl std::io::Write for StreamWriter<'_> {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.0
            .log
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .extend_from_slice(buf);
        let text = String::from_utf8_lossy(buf);
        if let Ok(mut handler) = self.0.on_event.lock() {
            handler(&text);
        }
        Ok(buf.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

fn append_log(log: &mut Vec<u8>, on_event: &mut (dyn FnMut(&str) + Send), text: &str) {
    log.extend_from_slice(text.as_bytes());
    on_event(text);
}

fn deploy_with_env(
    dirs: &Dirs,
    data: &Value,
    env: deploy::Env,
    on_event: &mut (dyn FnMut(&str) + Send),
) -> Result<Value, String> {
    let id = string_field(data, "id")?;
    let previous_domain = read_access_domains(dirs).get(&id).cloned();
    let profile_name = data
        .get("profile")
        .and_then(Value::as_str)
        .unwrap_or(deploy::DEFAULT_PROFILE)
        .to_string();
    if !deploy::valid_profile(&profile_name) {
        return Err("profile must be compat, balanced or strict".into());
    }
    let target = target(dirs, &id)?;
    let root = match data
        .get("source")
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty())
    {
        Some(path) => PathBuf::from(path),
        None => deploy::find_source(Path::new(&dirs.root)).map_err(|e| e.to_string())?,
    };
    if fs::metadata(root.join("server").join("deploy.sh")).is_err() {
        return Err(format!(
            "{} does not contain server/deploy.sh",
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
        append_log(
            &mut log,
            on_event,
            &format!(
                "{}\t{}\t{}\n",
                finding.status.to_uppercase(),
                finding.name,
                finding.detail
            ),
        );
    }
    if deploy::blocking(&findings) {
        let _ = client.close();
        return Err("preflight failed; nothing was changed on the server".into());
    }
    append_log(
        &mut log,
        on_event,
        &format!(
            "plan: profile={profile_name} source={} rev={} bundle={}KB env={}\n",
            root.display(),
            deploy::revision(&root),
            archive.len() / 1024,
            env.keys().join(" ")
        ),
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
    let env_content = env.for_deploy(data.get("profile").and_then(Value::as_str));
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
    let shared = std::sync::Arc::new(SharedLog {
        log: std::sync::Mutex::new(&mut log),
        on_event: std::sync::Mutex::new(on_event),
    });
    let code = match client.run(
        &remote::as_root(sudo, &deploy::run_deploy_cmd()),
        None,
        &mut StreamWriter(std::sync::Arc::clone(&shared)),
        &mut StreamWriter(std::sync::Arc::clone(&shared)),
    ) {
        Ok(code) => code,
        Err(error) => {
            let _ = client.close();
            return Err(format!("connection lost during deploy ({error})"));
        }
    };
    drop(shared);
    if code != 0 {
        let _ = client.close();
        return Err(format!("deploy.sh exited with {code}"));
    }
    let fetched = fetch_profile_with(&client, dirs, &target);
    let _ = client.close();
    let fetched = fetched?;
    append_log(&mut log, on_event, &format!("{fetched}\n"));
    let domain = env.get("EASYNET_DOMAIN").trim().to_string();
    if !domain.is_empty() {
        let _ = record_access_domain(dirs, &id, &domain);
    }
    let mut dns_cleanup: Option<Value> = None;
    if let Some(old) = previous_domain {
        let old = old.trim().to_string();
        if !old.is_empty()
            && !domain.is_empty()
            && !old.eq_ignore_ascii_case(&domain)
            && !old.to_ascii_lowercase().ends_with(".sslip.io")
        {
            let bound = server_dns_account(dirs, &id);
            let deleted = bound
                .as_deref()
                .and_then(|account| dns_account_dirs(dirs, account).ok())
                .map(|account_dirs| dns::delete_host_records(&account_dirs, &old))
                .unwrap_or_else(|| dns::delete_host_records(dirs, &old));
            let info = match deleted {
                Ok(removed) => {
                    append_log(
                        &mut log,
                        on_event,
                        &format!("; DNS {old}: removed {removed} old record(s)\n"),
                    );
                    json!({"host": old, "removed": removed, "error": null})
                }
                Err(error) => {
                    append_log(
                        &mut log,
                        on_event,
                        &format!("; DNS cleanup skipped for {old}: {error}\n"),
                    );
                    json!({"host": old, "removed": null, "error": error.to_string()})
                }
            };
            dns_cleanup = Some(info);
        }
    }
    let mut value = servers_value(dirs)?;
    value["message"] = json!(fetched);
    value["log"] = json!(String::from_utf8_lossy(&log));
    if let Some(cleanup) = dns_cleanup {
        value["dns_cleanup"] = cleanup;
    }
    Ok(value)
}

fn profile_json(profile: &profiles::ImportedProfile) -> Value {
    let selected_node_name = profile
        .nodes
        .iter()
        .find(|node| node.id == profile.selected_node_id)
        .map(|node| node.name.clone())
        .unwrap_or_default();
    json!({
        "id": profile.id,
        "name": profile.name,
        "source_format": profile.source_format,
        "engine": profile.engine,
        "created_at": profile.created_at,
        "updated_at": profile.updated_at,
        "selected_node_id": profile.selected_node_id,
        "selected_node_name": selected_node_name,
        "node_count": profile.nodes.len(),
        "supported_node_count": profile.nodes.iter().filter(|node| node.supported).count(),
        "error": profile.error,
        "warnings": profile.warnings,
        "source_masked": profiles::redact_url(&profile.source_url),
        "last_refresh": profile.last_refresh,
        "nodes": profile.nodes,
        "skipped_nodes": profiles::service::skipped_nodes(profile),
    })
}

fn profiles_payload(dirs: &Dirs) -> Result<Value, String> {
    let listed = profiles::service::backfill_locations(dirs).map_err(|error| error.to_string())?;
    let items: Vec<Value> = listed.iter().map(profile_json).collect();
    Ok(json!({"profiles": items}))
}

fn profiles_list(dirs: &Dirs) -> Result<Value, String> {
    profiles_payload(dirs)
}

fn profiles_import(dirs: &Dirs, data: &Value) -> Result<Value, String> {
    let url = string_field(data, "url")?;
    let name = optional_string(data, "name");
    let profile = profiles::service::import_url(dirs, &url, name.as_deref())
        .map_err(|error| error.to_string())?;
    let mut value = profiles_payload(dirs)?;
    let supported = profile.nodes.iter().filter(|node| node.supported).count();
    let skipped = profile.nodes.len().saturating_sub(supported);
    value["profile"] = profile_json(&profile);
    value["message"] = json!(format!(
        "已导入 {} 个可用节点{}",
        supported,
        if skipped > 0 {
            format!("，跳过 {skipped} 个不支持或不安全节点")
        } else {
            String::new()
        }
    ));
    Ok(value)
}

fn profiles_refresh(dirs: &Dirs, data: &Value) -> Result<Value, String> {
    let id = string_field(data, "id")?;
    let profile =
        profiles::service::refresh_profile(dirs, &id).map_err(|error| error.to_string())?;
    let mut value = profiles_payload(dirs)?;
    value["profile"] = profile_json(&profile);
    value["message"] = json!("订阅已刷新");
    Ok(value)
}

fn profiles_select_node(dirs: &Dirs, data: &Value) -> Result<Value, String> {
    let id = string_field(data, "id")?;
    let node_id = string_field(data, "node_id")?;
    let profile =
        profiles::service::select_node(dirs, &id, &node_id).map_err(|error| error.to_string())?;
    let mut value = profiles_payload(dirs)?;
    value["profile"] = profile_json(&profile);
    value["message"] = json!(format!("已选择节点：{node_id}"));
    Ok(value)
}

fn profiles_test_latency(dirs: &Dirs, data: &Value) -> Result<Value, String> {
    let id = string_field(data, "id")?;
    let apply = bool_field(data, "apply", false);
    let timeout_ms = data
        .get("timeout_ms")
        .and_then(Value::as_u64)
        .unwrap_or(2500);
    let latencies = profiles::service::measure_node_latency(dirs, &id, timeout_ms)
        .map_err(|error| error.to_string())?;
    let fastest = latencies
        .iter()
        .filter_map(|item| item.latency_ms.map(|ms| (ms, item.id.clone())))
        .min_by(|left, right| left.0.cmp(&right.0).then_with(|| left.1.cmp(&right.1)));
    let mut profile = profiles::load_profile(dirs, &id)
        .map_err(|error| error.to_string())?
        .ok_or_else(|| format!("找不到已导入的订阅：{id}"))?;
    let message = if apply {
        if let Some((latency_ms, node_id)) = fastest.clone() {
            if node_id != profile.selected_node_id {
                profile = profiles::service::select_node(dirs, &id, &node_id)
                    .map_err(|error| error.to_string())?;
            }
            let node_name = profile
                .nodes
                .iter()
                .find(|node| node.id == node_id)
                .map(|node| node.name.clone())
                .unwrap_or_else(|| node_id.clone());
            format!("已选择最快节点：{node_name}（{latency_ms} ms）")
        } else {
            "测速完成，未找到可用节点".into()
        }
    } else {
        format!("测速完成（{} 个节点）", latencies.len())
    };
    let mut value = profiles_payload(dirs)?;
    value["id"] = json!(id);
    value["profile"] = profile_json(&profile);
    value["latencies"] = json!(latencies);
    value["fast_node_id"] = match fastest {
        Some((_, node_id)) => json!(node_id),
        None => Value::Null,
    };
    value["selected_node_id"] = json!(profile.selected_node_id);
    value["message"] = json!(message);
    Ok(value)
}

fn profiles_delete(dirs: &Dirs, data: &Value) -> Result<Value, String> {
    let id = string_field(data, "id")?;
    let removed =
        profiles::service::remove_profile(dirs, &id).map_err(|error| error.to_string())?;
    let mut value = profiles_payload(dirs)?;
    value["message"] = json!(if removed {
        "订阅已删除"
    } else {
        "订阅不存在"
    });
    Ok(value)
}

fn profiles_export(dirs: &Dirs, data: &Value) -> Result<Value, String> {
    let id = string_field(data, "id")?;
    let link = profiles::service::export_link(dirs, &id).map_err(|error| error.to_string())?;
    Ok(json!({"id": id, "links": [link]}))
}

fn prepare_vpn(dirs: &Dirs, data: &Value) -> Result<Value, String> {
    let id = string_field(data, "id")?;
    if profiles::valid_profile_id(&id) {
        let profile = profiles::load_profile(dirs, &id)
            .map_err(|error| error.to_string())?
            .ok_or_else(|| format!("找不到已导入的订阅：{id}"))?;
        let config =
            profiles::service::rendered_config(dirs, &id).map_err(|error| error.to_string())?;
        return Ok(json!({"id": id, "engine": profile.engine, "config": config}));
    }
    let target = target(dirs, &id)?;
    let profile = Profile::new(dirs.profile(&target.id));
    if !profile.has(engine::Format::SingBox) {
        return Err(format!(
            "no sing-box config for {id}; run profile fetch first"
        ));
    }
    // Refuse to start a local tunnel for a server that no longer exists or
    // whose host identity changed; otherwise libbox reports "connected" while
    // every packet is black-holed.
    let _ = server_reachability(dirs, &id)?;
    let source =
        state::read_secret(&profile.path(engine::Format::SingBox)).map_err(|e| e.to_string())?;
    let routing = routing_mode_for(dirs, &id);
    let custom_rules = read_custom_rules(dirs)
        .get(&target.id)
        .cloned()
        .unwrap_or_default();
    let dns = dns_config_from_value(read_routing_dns(dirs).get(&target.id));
    let config = engine::default_engine()
        .prepare(
            &source,
            Options {
                listen_port: 17890,
                mode: Mode::Tun,
                routing,
                custom_rules,
                dns,
            },
        )
        .map_err(|e| e.to_string())?;
    let mut value = json!({"id": id, "config": String::from_utf8_lossy(&config)});
    if routing == RoutingMode::Smart {
        let cache_dir = dirs.root.join("rules").join(&target.id);
        let prepared = easynet_core::rule_cache::prepare_for_runtime(&config, &cache_dir)?;
        value["config"] = json!(String::from_utf8_lossy(&prepared.config));
        if !prepared.rule_sets.is_empty() {
            value["rule_sets"] = json!(prepared.rule_sets);
        }
        if !prepared.warnings.is_empty() {
            value["warnings"] = json!(prepared.warnings);
        }
    }
    Ok(value)
}

fn bool_field(data: &Value, key: &str, default: bool) -> bool {
    data.get(key).and_then(Value::as_bool).unwrap_or(default)
}

fn optional_string(data: &Value, key: &str) -> Option<String> {
    data.get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_string)
}

fn require_confirm(data: &Value) -> Result<(), String> {
    if !bool_field(data, "confirmed", false) {
        return Err("confirmation required (confirmed=true)".into());
    }
    Ok(())
}

fn valid_account_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
        && !id.starts_with('-')
}

fn account_dir(dirs: &Dirs, kind: &str, id: &str) -> PathBuf {
    dirs.root.join("accounts").join(kind).join(id)
}

fn account_meta_key(kind: &str, id: &str) -> String {
    format!("account:{kind}:{id}")
}

fn read_account_meta(dirs: &Dirs, kind: &str, id: &str) -> Option<Value> {
    if !valid_account_id(id) {
        return None;
    }
    let store = Store::open(dirs).ok()?;
    let key = account_meta_key(kind, id);
    let legacy = account_dir(dirs, kind, id).join("account.json");
    if store.get::<Value>(&key).ok().flatten().is_none() && legacy.is_file() {
        let _ = store.import_legacy::<Value>(&key, &legacy);
    }
    store.get::<Value>(&key).ok().flatten()
}

fn write_account_meta(
    dirs: &Dirs,
    kind: &str,
    id: &str,
    provider: &str,
    label: &str,
) -> Result<(), String> {
    if !valid_account_id(id) {
        return Err(format!("invalid account id {id:?}"));
    }
    if kind == "cloud" && !cloud::PROVIDERS.contains(&provider) {
        return Err(format!("unknown cloud provider {provider:?}"));
    }
    if kind == "dns" && provider != "cloudflare" {
        return Err(format!("unknown DNS provider {provider:?}"));
    }
    let dir = account_dir(dirs, kind, id);
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let store = Store::open(dirs).map_err(|e| e.to_string())?;
    store
        .put(
            &account_meta_key(kind, id),
            &json!({
                "version": 1,
                "id": id,
                "provider": provider,
                "label": label,
            }),
        )
        .map_err(|e| e.to_string())
}

fn next_account_id(dirs: &Dirs, kind: &str, provider: &str, reserved: &[&str]) -> String {
    for n in 2..10000 {
        let id = format!("{provider}-{n}");
        if reserved.contains(&id.as_str()) {
            continue;
        }
        if !account_dir(dirs, kind, &id).exists() {
            return id;
        }
    }
    format!("{provider}-{}", now_unix_pub())
}

fn now_unix_pub() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn cloud_accounts(dirs: &Dirs) -> Result<Value, String> {
    let mut accounts: Vec<Value> = Vec::new();
    if cloud::load_key(dirs, "vultr").is_ok() {
        accounts.push(json!({
            "id": "vultr",
            "provider": "vultr",
            "label": "Vultr",
            "configured": true,
        }));
    }
    let root = dirs.root.join("accounts").join("cloud");
    if root.is_dir() {
        let mut entries: Vec<PathBuf> = fs::read_dir(&root)
            .map_err(|e| e.to_string())?
            .filter_map(|entry| entry.ok().map(|e| e.path()))
            .filter(|path| path.is_dir())
            .collect();
        entries.sort();
        for path in entries {
            let Some(id) = path.file_name().and_then(|name| name.to_str()) else {
                continue;
            };
            if !valid_account_id(id) {
                continue;
            }
            let Some(meta) = read_account_meta(dirs, "cloud", id) else {
                continue;
            };
            let provider = meta
                .get("provider")
                .and_then(Value::as_str)
                .unwrap_or("vultr")
                .to_string();
            if !cloud::PROVIDERS.contains(&provider.as_str()) {
                continue;
            }
            let label = meta
                .get("label")
                .and_then(Value::as_str)
                .unwrap_or(id)
                .to_string();
            let key_path = path.join("providers").join(format!("{provider}.key"));
            accounts.push(json!({
                "id": id,
                "provider": provider,
                "label": label,
                "configured": key_path.is_file(),
            }));
        }
    }
    Ok(json!({"accounts": accounts}))
}

fn cloud_provider(
    dirs: &Dirs,
    data: &Value,
) -> Result<(String, String, Box<dyn Provider>), String> {
    if let Some(account) = optional_string(data, "account")
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
    {
        if account == "vultr" {
            let name = optional_string(data, "provider").unwrap_or_else(|| "vultr".into());
            let provider = cloud::provider(dirs, &name).map_err(|e| e.to_string())?;
            return Ok((account, name, provider));
        }
        if !valid_account_id(&account) {
            return Err(format!("invalid cloud account {account:?}"));
        }
        let meta = read_account_meta(dirs, "cloud", &account)
            .ok_or_else(|| format!("unknown cloud account {account:?}"))?;
        let name = meta
            .get("provider")
            .and_then(Value::as_str)
            .unwrap_or("vultr")
            .to_string();
        if !cloud::PROVIDERS.contains(&name.as_str()) {
            return Err(format!("unknown cloud provider {name:?}"));
        }
        let key_path = account_dir(dirs, "cloud", &account)
            .join("providers")
            .join(format!("{name}.key"));
        let key_bytes = state::read_secret(&key_path)
            .map_err(|_| format!("cloud account {account:?} has no saved API key"))?;
        let key = String::from_utf8(key_bytes).map_err(|_| "saved API key is not UTF-8")?;
        let provider = cloud::provider_with_key(&name, key.trim()).map_err(|e| e.to_string())?;
        return Ok((account, name, provider));
    }
    let name = optional_string(data, "provider").unwrap_or_else(|| "vultr".into());
    let provider = cloud::provider(dirs, &name).map_err(|e| e.to_string())?;
    Ok((name.clone(), name, provider))
}

fn reconcile_managed_group(
    dirs: &Dirs,
    provider: &dyn Provider,
    group: Vec<CloudMeta>,
    removed: &mut Vec<Value>,
    warnings: &mut Vec<String>,
) -> Vec<CloudMeta> {
    let instances = match provider.instances() {
        Ok(instances) => instances,
        Err(error) => {
            warnings.push(error.to_string());
            return group;
        }
    };
    let mut kept = Vec::new();
    for meta in group {
        if instances
            .iter()
            .any(|instance| instance.id == meta.instance_id)
        {
            kept.push(meta);
            continue;
        }
        match finalize_destroyed_server(dirs, &meta.server, &meta.host) {
            Ok(dns_note) => removed.push(json!({
                "server": meta.server,
                "instance_id": meta.instance_id,
                "label": meta.label,
                "dns": dns_note,
            })),
            Err(error) => {
                warnings.push(format!("{}: {error}", meta.server));
                kept.push(meta);
            }
        }
    }
    kept
}

fn cloud_managed(dirs: &Dirs, data: &Value) -> Result<Value, String> {
    let metas = cloud::list_meta(dirs).map_err(|e| e.to_string())?;
    let account = optional_string(data, "account")
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty());
    let metas: Vec<CloudMeta> = match account {
        None => metas,
        Some(account) if account == "vultr" => metas
            .into_iter()
            .filter(|meta| meta.account_id.as_deref().is_none_or(|id| id == "vultr"))
            .collect(),
        Some(account) => metas
            .into_iter()
            .filter(|meta| meta.account_id.as_deref() == Some(account.as_str()))
            .collect(),
    };
    if !data.get("verify").and_then(Value::as_bool).unwrap_or(false) {
        return Ok(json!({"instances": metas, "removed": [], "warnings": []}));
    }
    // Reconcile check: verify each group against its cloud account once.
    let mut groups: BTreeMap<(Option<String>, String), Vec<CloudMeta>> = BTreeMap::new();
    for meta in metas {
        groups
            .entry((meta.account_id.clone(), meta.provider.clone()))
            .or_default()
            .push(meta);
    }
    let mut kept = Vec::new();
    let mut removed = Vec::new();
    let mut warnings = Vec::new();
    for ((account_id, provider_name), group) in groups {
        let provider_args = match account_id.as_deref() {
            Some(account) => json!({"account": account, "provider": provider_name}),
            None => json!({"provider": provider_name}),
        };
        match cloud_provider(dirs, &provider_args) {
            Ok((_account, _name, provider)) => kept.extend(reconcile_managed_group(
                dirs,
                provider.as_ref(),
                group,
                &mut removed,
                &mut warnings,
            )),
            Err(error) => {
                warnings.push(error);
                kept.extend(group);
            }
        }
    }
    kept.sort_by(|a, b| a.server.cmp(&b.server));
    removed.sort_by(|a, b| {
        let left = a.get("server").and_then(Value::as_str).unwrap_or("");
        let right = b.get("server").and_then(Value::as_str).unwrap_or("");
        left.cmp(right)
    });
    Ok(json!({"instances": kept, "removed": removed, "warnings": warnings}))
}

fn cloud_status(dirs: &Dirs, data: &Value) -> Result<Value, String> {
    let name = optional_string(data, "provider").unwrap_or_else(|| "vultr".into());
    if !cloud::PROVIDERS.contains(&name.as_str()) {
        return Err(format!("unknown cloud provider {name:?}"));
    }
    if let Some(account) = optional_string(data, "account")
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
    {
        let configured = if account == "vultr" {
            cloud::load_key(dirs, &name).is_ok()
        } else {
            if !valid_account_id(&account) {
                return Err(format!("invalid cloud account {account:?}"));
            }
            read_account_meta(dirs, "cloud", &account)
                .map(|meta| {
                    let provider = meta
                        .get("provider")
                        .and_then(Value::as_str)
                        .unwrap_or(name.as_str());
                    account_dir(dirs, "cloud", &account)
                        .join("providers")
                        .join(format!("{provider}.key"))
                        .is_file()
                })
                .unwrap_or(false)
        };
        return Ok(json!({"provider": name, "account": account, "configured": configured}));
    }
    let configured = cloud::load_key(dirs, &name).is_ok();
    Ok(json!({"provider": name, "configured": configured}))
}

fn cloud_auth_required(provider_name: &str, key: &str) -> Result<(), String> {
    let provider = cloud::provider_with_key(provider_name, key).map_err(|e| e.to_string())?;
    provider.validate().map_err(|error| {
        let text = error.to_string();
        if text.contains("HTTP 401") || text.contains("HTTP 403") {
            format!("{text}; Vultr API Key must be valid and have All APIs permissions")
        } else {
            text
        }
    })
}

fn cloud_auth(dirs: &Dirs, data: &Value) -> Result<Value, String> {
    let provider_name = optional_string(data, "provider").unwrap_or_else(|| "vultr".into());
    if !cloud::PROVIDERS.contains(&provider_name.as_str()) {
        return Err(format!("unknown cloud provider {provider_name:?}"));
    }
    let key = string_field(data, "key")?;
    let validate = bool_field(data, "validate", false);
    if let Some(account) = optional_string(data, "account")
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
    {
        if account == "vultr" {
            if validate {
                cloud_auth_required(&provider_name, key.trim())?;
            }
            let path = cloud::store_key(dirs, &provider_name, &key).map_err(|e| e.to_string())?;
            return Ok(json!({
                "provider": provider_name,
                "account": account,
                "configured": true,
                "message": format!("API key saved ({} mode 600)", path.display())
            }));
        }
        if !valid_account_id(&account) {
            return Err(format!("invalid cloud account {account:?}"));
        }
        let meta = read_account_meta(dirs, "cloud", &account)
            .ok_or_else(|| format!("unknown cloud account {account:?}"))?;
        let provider = meta
            .get("provider")
            .and_then(Value::as_str)
            .unwrap_or(provider_name.as_str())
            .to_string();
        if !cloud::PROVIDERS.contains(&provider.as_str()) {
            return Err(format!("unknown cloud provider {provider:?}"));
        }
        if validate {
            cloud_auth_required(&provider, key.trim())?;
        }
        let acct_dirs = Dirs {
            root: account_dir(dirs, "cloud", &account),
        };
        let path = cloud::store_key(&acct_dirs, &provider, &key).map_err(|e| e.to_string())?;
        return Ok(json!({
            "provider": provider,
            "account": account,
            "configured": true,
            "message": format!("API key saved ({} mode 600)", path.display())
        }));
    }
    if let Some(label) = optional_string(data, "label")
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
    {
        if validate {
            cloud_auth_required(&provider_name, key.trim())?;
        }
        let id = next_account_id(dirs, "cloud", &provider_name, &["vultr"]);
        let acct_dirs = Dirs {
            root: account_dir(dirs, "cloud", &id),
        };
        let path = cloud::store_key(&acct_dirs, &provider_name, &key).map_err(|e| e.to_string())?;
        write_account_meta(dirs, "cloud", &id, &provider_name, &label)?;
        return Ok(json!({
            "provider": provider_name,
            "account": id,
            "configured": true,
            "message": format!("API key saved ({} mode 600)", path.display())
        }));
    }
    if validate {
        cloud_auth_required(&provider_name, key.trim())?;
    }
    let path = cloud::store_key(dirs, &provider_name, &key).map_err(|e| e.to_string())?;
    Ok(
        json!({"provider": provider_name, "configured": true, "message": format!("API key saved ({} mode 600)", path.display())}),
    )
}

fn cloud_logout(dirs: &Dirs, data: &Value) -> Result<Value, String> {
    let provider = optional_string(data, "provider").unwrap_or_else(|| "vultr".into());
    if !cloud::PROVIDERS.contains(&provider.as_str()) {
        return Err(format!("unknown cloud provider {provider:?}"));
    }
    if let Some(account) = optional_string(data, "account")
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
    {
        if account == "vultr" {
            let removed = cloud::clear_key(dirs, &provider).map_err(|e| e.to_string())?;
            let configured = cloud::load_key(dirs, &provider).is_ok();
            return Ok(json!({
                "provider": provider,
                "account": account,
                "configured": configured,
                "removed": removed,
                "message": if configured { "local key file removed, but an environment API key is still active" } else if removed { "provider API key removed from this device" } else { "no saved provider API key" }
            }));
        }
        if !valid_account_id(&account) {
            return Err(format!("invalid cloud account {account:?}"));
        }
        let dir = account_dir(dirs, "cloud", &account);
        let removed = if dir.exists() {
            let meta = fs::symlink_metadata(&dir).map_err(|e| e.to_string())?;
            if !meta.file_type().is_dir() || meta.file_type().is_symlink() {
                return Err(format!("cloud account path {account:?} is unsafe"));
            }
            fs::remove_dir_all(&dir).map_err(|e| e.to_string())?;
            true
        } else {
            false
        };
        return Ok(json!({
            "provider": provider,
            "account": account,
            "configured": false,
            "removed": removed,
            "message": "provider account removed from this device"
        }));
    }
    let removed = cloud::clear_key(dirs, &provider).map_err(|e| e.to_string())?;
    let configured = cloud::load_key(dirs, &provider).is_ok();
    let message = if configured {
        "local key file removed, but an environment API key is still active"
    } else if removed {
        "provider API key removed from this device"
    } else {
        "no saved provider API key"
    };
    Ok(json!({"provider": provider, "configured": configured, "message": message}))
}

fn cloud_plans(dirs: &Dirs, data: &Value) -> Result<Value, String> {
    let (_account, name, provider) = cloud_provider(dirs, data)?;
    let region = optional_string(data, "region");
    let ipv4 = bool_field(data, "ipv4", false);
    let min_memory = data.get("min_memory").and_then(Value::as_u64).unwrap_or(0);
    let limit = data.get("limit").and_then(Value::as_u64).unwrap_or(50) as usize;
    provider.validate().map_err(|error| {
        let text = error.to_string();
        if text.contains("HTTP 401") || text.contains("HTTP 403") {
            format!("{text}; Vultr API Key must be valid and have All APIs permissions")
        } else {
            text
        }
    })?;
    let mut plans = provider.plans().map_err(|e| e.to_string())?;
    plans.retain(|plan| {
        (!ipv4 || plan.supports_ipv4)
            && plan.ram_mb >= min_memory
            && region
                .as_ref()
                .is_none_or(|want| plan.locations.iter().any(|location| location == want))
    });
    plans.sort_by(|a, b| {
        a.monthly_usd
            .partial_cmp(&b.monthly_usd)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| a.id.cmp(&b.id))
    });
    plans.truncate(limit);
    Ok(json!({"provider": name, "plans": plans}))
}

fn cloud_regions(dirs: &Dirs, data: &Value) -> Result<Value, String> {
    let (_account, name, provider) = cloud_provider(dirs, data)?;
    let mut regions = provider.regions().map_err(|e| e.to_string())?;
    regions.sort_by(|a, b| a.id.cmp(&b.id));
    Ok(json!({"provider": name, "regions": regions}))
}

fn cloud_os(dirs: &Dirs, data: &Value) -> Result<Value, String> {
    let (_account, name, provider) = cloud_provider(dirs, data)?;
    let family = optional_string(data, "family");
    let mut images = provider.os_images().map_err(|e| e.to_string())?;
    images.retain(|image| {
        family.as_ref().is_none_or(|want| {
            image.family.eq_ignore_ascii_case(want)
                || image
                    .name
                    .to_ascii_lowercase()
                    .contains(&want.to_ascii_lowercase())
        })
    });
    images.sort_by(|a, b| a.name.cmp(&b.name).then_with(|| a.id.cmp(&b.id)));
    Ok(json!({"provider": name, "os": images}))
}

fn cloud_instances(dirs: &Dirs, data: &Value) -> Result<Value, String> {
    let (_account, name, provider) = cloud_provider(dirs, data)?;
    let mut instances = provider.instances().map_err(|e| e.to_string())?;
    instances.sort_by(|a, b| a.label.cmp(&b.label).then_with(|| a.id.cmp(&b.id)));
    Ok(json!({"provider": name, "instances": instances}))
}

fn trust_new_host(dirs: &Dirs, id: &str, host: &str) -> Result<String, String> {
    let ep = Endpoint {
        host: host.to_string(),
        port: 22,
        user: "root".into(),
    };
    let key = remote::fetch_host_key(&ep)
        .map_err(|e| format!("could not read host key from {}: {e}", ep.addr()))?;
    dirs.ensure_root().map_err(|e| e.to_string())?;
    let trust = Trust::new(dirs.known_hosts());
    // Newly-created managed instances can reuse an IP from a destroyed instance;
    // replace any stale host key for this endpoint with the fresh one.
    trust.replace(&ep, &key).map_err(|e| e.to_string())?;
    Ok(format!("trusted {id} ({})", key.fingerprint))
}

fn cloud_create(dirs: &Dirs, data: &Value) -> Result<Value, String> {
    require_confirm(data)?;
    let name = string_field(data, "id")?;
    if !inventory::valid_id(&name) {
        return Err("invalid NAME (letters, digits, - and _; must start with a letter)".into());
    }
    let plan_id = string_field(data, "plan")?;
    let region_id = string_field(data, "region")?;
    let label = optional_string(data, "label").unwrap_or_else(|| name.clone());
    let (account_id, provider_name, provider) = cloud_provider(dirs, data)?;
    let plans = provider.plans().map_err(|e| e.to_string())?;
    let plan = plans
        .iter()
        .find(|plan| plan.id == plan_id)
        .cloned()
        .ok_or_else(|| format!("unknown plan {plan_id:?}"))?;
    if !plan.supports_ipv4 {
        return Err(format!(
            "plan {} is IPv6-only; EasyNet requires IPv4",
            plan.id
        ));
    }
    let regions = provider.regions().map_err(|e| e.to_string())?;
    if !regions.iter().any(|region| region.id == region_id) {
        return Err(format!("unknown region {region_id:?}"));
    }
    if !plan.locations.iter().any(|location| location == &region_id) {
        return Err(format!(
            "plan {} is not available in {} (available: {})",
            plan.id,
            region_id,
            plan.locations.join(", ")
        ));
    }
    let images = provider.os_images().map_err(|e| e.to_string())?;
    let image = if let Some(id) = data.get("os_id").and_then(Value::as_u64) {
        let id = id as u32;
        images
            .iter()
            .find(|image| image.id == id)
            .cloned()
            .ok_or_else(|| format!("unknown OS id {id}"))?
    } else if let Some(os_name) = optional_string(data, "os_name") {
        images
            .iter()
            .find(|image| image.name.eq_ignore_ascii_case(&os_name))
            .cloned()
            .ok_or_else(|| format!("unknown OS name {os_name:?}"))?
    } else {
        return Err("specify os_id or os_name".into());
    };
    if let Some(existing) = provider
        .instances()
        .map_err(|e| e.to_string())?
        .into_iter()
        .find(|instance| instance.label.eq_ignore_ascii_case(&label))
    {
        return Err(format!(
            "instance label {label:?} already exists (id {}); refusing to modify it",
            existing.id
        ));
    }
    let snapshot = desktop_dirs(dirs)?;
    if snapshot.targets.iter().any(|target| target.id == name) {
        return Err(format!("server {name} is already in inventory"));
    }
    if cloud::load_meta(dirs, &name)
        .map_err(|e| e.to_string())?
        .is_some()
    {
        return Err(format!("cloud metadata for {name} already exists"));
    }
    let hostname = optional_string(data, "hostname").unwrap_or_else(|| {
        let lower: String = label
            .to_ascii_lowercase()
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || c == '-' {
                    c
                } else {
                    '-'
                }
            })
            .collect();
        lower.trim_matches('-').to_string()
    });
    if hostname.is_empty() || hostname.len() > 63 {
        return Err("invalid hostname".into());
    }
    let public_key = match optional_string(data, "public_key") {
        Some(key) => key,
        None => {
            let app_public = dirs.root.join("ssh").join("id_ed25519.pub");
            if app_public.is_file() {
                cloud::local_public_key(&app_public).map_err(|e| e.to_string())?
            } else {
                let home = std::env::var("HOME").map_err(|_| "missing public_key".to_string())?;
                cloud::local_public_key(Path::new(&home).join(".ssh/id_ed25519.pub").as_path())
                    .map_err(|e| e.to_string())?
            }
        }
    };
    if public_key.contains('\n') || public_key.trim().is_empty() {
        return Err("public_key must be one OpenSSH public key line".into());
    }
    let key_name = optional_string(data, "ssh_key_name").unwrap_or_else(|| "easynet-mobile".into());
    let key_id = provider
        .ensure_ssh_key(&key_name, public_key.trim())
        .map_err(|e| e.to_string())?;
    let created = provider
        .create_instance(&CreateRequest {
            label: label.clone(),
            hostname: hostname.clone(),
            region: region_id.clone(),
            plan: plan.id.clone(),
            os_id: image.id,
            ssh_key_ids: vec![key_id],
            backups: false,
        })
        .map_err(|e| e.to_string())?;
    let mut meta = CloudMeta {
        version: 1,
        provider: provider_name,
        server: name.clone(),
        instance_id: created.id.clone(),
        label: label.clone(),
        host: created.main_ip.clone(),
        region: region_id.clone(),
        plan: plan.id.clone(),
        os_id: image.id,
        monthly_usd: plan.monthly_usd,
        hourly_usd: plan.hourly_usd,
        created_unix: cloud::now_unix(),
        account_id: Some(account_id.clone()),
    };
    cloud::save_meta(dirs, &meta).map_err(|e| e.to_string())?;
    let wait_seconds = data
        .get("wait_seconds")
        .and_then(Value::as_u64)
        .unwrap_or(600);
    let deadline = Instant::now() + Duration::from_secs(wait_seconds);
    let active = loop {
        match provider
            .get_instance(&created.id)
            .map_err(|e| e.to_string())?
        {
            Some(instance)
                if instance.status == "active"
                    && !instance.main_ip.is_empty()
                    && instance.main_ip != "0.0.0.0" =>
            {
                break instance;
            }
            Some(instance) => {
                if Instant::now() >= deadline {
                    return Err(format!(
                        "timed out waiting for instance {} (status={}, ip={})",
                        created.id, instance.status, instance.main_ip
                    ));
                }
            }
            None => {
                return Err(format!(
                    "instance {} disappeared after creation",
                    created.id
                ));
            }
        }
        std::thread::sleep(Duration::from_secs(5));
    };
    meta.host = active.main_ip.clone();
    cloud::save_meta(dirs, &meta).map_err(|e| e.to_string())?;
    let target = Target {
        id: name.clone(),
        kind: "ExistingServer".into(),
        ssh: Ssh {
            host: active.main_ip.clone(),
            port: 22,
            user: "root".into(),
        },
        credential_ref: "cred_agent".into(),
        privilege: Privilege {
            mode: "effective-root".into(),
            sudo_policy: String::new(),
        },
    };
    target
        .validate()
        .map_err(|_| "provider returned an invalid IP".to_string())?;
    let snapshot = desktop_dirs(dirs)?;
    inventory::mutate(&dirs.inventory(), "add", &name, target, snapshot.generation)
        .map_err(describe_inventory)?;
    let trusted;
    loop {
        match trust_new_host(dirs, &name, &active.main_ip) {
            Ok(message) => {
                trusted = message;
                break;
            }
            Err(error) => {
                if Instant::now() >= deadline {
                    return Err(format!(
                        "instance {} created, but SSH trust failed: {error}",
                        active.id
                    ));
                }
                std::thread::sleep(Duration::from_secs(5));
            }
        }
    }
    let mut summary = format!(
        "instance {} ({}) ready at {}; {}",
        active.id, label, active.main_ip, trusted
    );
    if let Some(host) = optional_string(data, "dns_host") {
        let applied = dns::set_a(dirs, &host, &active.main_ip, true).map_err(|e| e.to_string())?;
        summary.push_str(&format!(
            "; DNS {} {} -> {}",
            applied.action, applied.host, applied.ip
        ));
    }
    if data.get("restore_backup").and_then(Value::as_str).is_some() {
        let mut restore = data.clone();
        restore["id"] = json!(name);
        let value = backup_restore(dirs, &restore)?;
        let mut out = servers_value(dirs)?;
        out["message"] = json!(summary);
        out["log"] = value.get("log").cloned().unwrap_or(Value::Null);
        return Ok(out);
    }
    if let (Some(env_path), Some(profile_name)) = (
        optional_string(data, "env_path"),
        optional_string(data, "profile"),
    ) {
        let mut deploy = json!({
            "id": name, "env_path": env_path, "profile": profile_name,
        });
        if let Some(source) = optional_string(data, "source") {
            deploy["source"] = json!(source);
        }
        let mut noop = |_: &str| {};
        let value = deploy_server(dirs, &deploy, &mut noop)?;
        let mut out = servers_value(dirs)?;
        out["message"] = json!(summary);
        out["log"] = value.get("log").cloned().unwrap_or(Value::Null);
        return Ok(out);
    }
    let mut out = servers_value(dirs)?;
    out["message"] = json!(summary);
    out["instance_id"] = json!(active.id);
    out["ip"] = json!(active.main_ip);
    Ok(out)
}

fn remove_server_if_present(dirs: &Dirs, id: &str) -> Result<(), String> {
    let snapshot = desktop_dirs(dirs)?;
    if snapshot.targets.iter().any(|target| target.id == id) {
        inventory::mutate(
            &dirs.inventory(),
            "remove",
            id,
            empty_target(),
            snapshot.generation,
        )
        .map_err(describe_inventory)?;
    }
    forget_access_domain(dirs, id);
    forget_server_dns_account(dirs, id);
    forget_routing_state(dirs, id);
    Ok(())
}

fn dns_account_roots(dirs: &Dirs, preferred: Option<&str>) -> Vec<Dirs> {
    let mut roots: Vec<Dirs> = Vec::new();
    let mut seen: Vec<PathBuf> = Vec::new();
    let push = |root: Dirs, roots: &mut Vec<Dirs>, seen: &mut Vec<PathBuf>| {
        if !seen.iter().any(|path| path == &root.root) {
            seen.push(root.root.clone());
            roots.push(root);
        }
    };
    if let Some(account) = preferred
        && let Ok(account_dirs) = dns_account_dirs(dirs, account)
    {
        push(account_dirs, &mut roots, &mut seen);
    }
    push(
        Dirs {
            root: dirs.root.clone(),
        },
        &mut roots,
        &mut seen,
    );
    let accounts_root = dirs.root.join("accounts").join("dns");
    if let Ok(entries) = fs::read_dir(&accounts_root) {
        let mut paths: Vec<PathBuf> = entries
            .flatten()
            .map(|entry| entry.path())
            .filter(|path| path.is_dir())
            .collect();
        paths.sort();
        for path in paths {
            let Some(id) = path.file_name().and_then(|name| name.to_str()) else {
                continue;
            };
            if !valid_account_id(id) {
                continue;
            }
            if read_account_meta(dirs, "dns", id).is_some() {
                push(Dirs { root: path }, &mut roots, &mut seen);
            }
        }
    }
    roots
}

fn cleanup_dns_for_server(dirs: &Dirs, id: &str) -> String {
    let host = read_access_domains(dirs)
        .get(id)
        .cloned()
        .or_else(|| domain_from_profile(dirs, id));
    let Some(host) = host else {
        return String::new();
    };
    let host = host.trim().to_ascii_lowercase();
    if host.is_empty() || host.ends_with(".sslip.io") {
        return String::new();
    }
    let preferred = server_dns_account(dirs, id);
    let roots = dns_account_roots(dirs, preferred.as_deref());
    let mut removed = 0usize;
    let mut errors: Vec<String> = Vec::new();
    for root in roots {
        match dns::delete_host_records(&root, &host) {
            Ok(count) => removed += count,
            Err(error) => {
                let message = error.to_string();
                if !message.contains("not under a configured zone") {
                    errors.push(message);
                }
            }
        }
    }
    if removed > 0 {
        format!("; DNS {host}: removed {removed} record(s)")
    } else if let Some(error) = errors.first() {
        format!("; DNS cleanup skipped for {host}: {error}")
    } else {
        format!("; DNS {host}: no records to clean")
    }
}

fn finalize_destroyed_server(dirs: &Dirs, id: &str, host: &str) -> Result<String, String> {
    // DNS cleanup must run before remove_server_if_present forgets the
    // persisted access domain and DNS account binding.
    let dns_note = cleanup_dns_for_server(dirs, id);
    cloud::remove_meta(dirs, id).map_err(|e| e.to_string())?;
    let _ = Trust::new(dirs.known_hosts()).forget(&Endpoint::new(host.to_string(), 22, "root"));
    let _ = remove_server_if_present(dirs, id);
    Ok(dns_note)
}

fn cloud_destroy(dirs: &Dirs, data: &Value) -> Result<Value, String> {
    require_confirm(data)?;
    let name = string_field(data, "id")?;
    let Some(meta) = cloud::load_meta(dirs, &name).map_err(|e| e.to_string())? else {
        return Err(format!(
            "refusing to destroy {name}: no EasyNet cloud metadata (pre-existing/production instances are never deleted)"
        ));
    };
    let provider = if let Some(account) = meta.account_id.clone() {
        let (_account, _name, provider) = cloud_provider(dirs, &json!({"account": account}))?;
        provider
    } else {
        cloud::provider(dirs, &meta.provider).map_err(|e| e.to_string())?
    };
    match provider
        .get_instance(&meta.instance_id)
        .map_err(|e| e.to_string())?
    {
        None => {
            let dns_note = finalize_destroyed_server(dirs, &name, &meta.host)?;
            Ok(json!({
                "message": format!("instance {} already absent; metadata removed{}", meta.instance_id, dns_note)
            }))
        }
        Some(instance) => {
            if instance.id != meta.instance_id || instance.label != meta.label {
                return Err(format!(
                    "provider instance mismatch for {name}; refusing to delete"
                ));
            }
            provider
                .delete_instance(&meta.instance_id)
                .map_err(|e| e.to_string())?;
            let dns_note = finalize_destroyed_server(dirs, &name, &meta.host)?;
            Ok(json!({
                "message": format!("destroy requested for {} ({}){}", meta.instance_id, meta.label, dns_note)
            }))
        }
    }
}

fn billing_fetch(dirs: &Dirs, data: &Value) -> Result<Value, String> {
    let (_account, _provider_name, provider) = cloud_provider(dirs, data)?;
    let billing = provider.billing().map_err(|e| e.to_string())?;
    serde_json::to_value(billing).map_err(|e| e.to_string())
}

fn backup_list(dirs: &Dirs, data: &Value) -> Result<Value, String> {
    let id = string_field(data, "id")?;
    if !inventory::valid_id(&id) {
        return Err(format!("invalid server id {id:?}"));
    }
    let manifests = backup::backup_list(dirs, &id).map_err(|e| e.to_string())?;
    let backups: Vec<Value> = manifests
        .into_iter()
        .map(|(_, manifest)| json!(manifest))
        .collect();
    let mut sources = vec![id.clone()];
    if let Ok(entries) = fs::read_dir(dirs.root.join("backups")) {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if name != id
                && inventory::valid_id(&name)
                && entry.file_type().is_ok_and(|t| t.is_dir())
            {
                sources.push(name);
            }
        }
    }
    sources.sort();
    Ok(json!({"id": id, "backups": backups,"sources":sources}))
}

fn backup_create(dirs: &Dirs, data: &Value) -> Result<Value, String> {
    let id = string_field(data, "id")?;
    let target = target(dirs, &id)?;
    let client = dial(dirs, &target)?;
    let sudo = target.privilege.mode == "sudo";
    let result = backup::create(&client, dirs, &id, &target.ssh.host, sudo);
    let _ = client.close();
    let manifest = result.map_err(|e| e.to_string())?;
    Ok(
        json!({"id": id, "manifest": manifest, "message": format!("backup created: {}", manifest.archive)}),
    )
}

fn backup_restore(dirs: &Dirs, data: &Value) -> Result<Value, String> {
    require_confirm(data)?;
    let id = string_field(data, "id")?;
    if !inventory::valid_id(&id) {
        return Err(format!("invalid server id {id:?}"));
    }
    let backup_server = optional_string(data, "backup_server").unwrap_or_else(|| id.clone());
    if !inventory::valid_id(&backup_server) {
        return Err(format!("invalid backup server {backup_server:?}"));
    }
    let archive_arg = optional_string(data, "archive").unwrap_or_else(|| "latest".into());
    let backup_dir = dirs.root.join("backups").join(&backup_server);
    let archive_path = if archive_arg == "latest" {
        let manifests = backup::backup_list(dirs, &backup_server).map_err(|e| e.to_string())?;
        let Some((_, latest)) = manifests.last() else {
            return Err(format!("no backups for {backup_server}"));
        };
        backup_dir.join(&latest.archive)
    } else {
        if archive_arg.contains('/')
            || archive_arg.contains('\\')
            || archive_arg.starts_with('.')
            || archive_arg.contains("..")
        {
            return Err("backup archive must be a file name under the backup directory".into());
        }
        let candidate = backup_dir.join(&archive_arg);
        if candidate.is_file() {
            candidate
        } else {
            return Err(format!("backup archive not found: {archive_arg}"));
        }
    };
    let manifest = backup::verify_backup_for(dirs, &backup_server, &archive_path)
        .map_err(|e| e.to_string())?;
    let target = target(dirs, &id)?;
    if optional_string(data, "expected_host").is_some_and(|host| host != target.ssh.host)
        || optional_string(data, "expected_sha256").is_some_and(|sha| sha != manifest.sha256)
    {
        return Err("restore target or backup changed; review again".into());
    }
    let root = match optional_string(data, "source") {
        Some(path) => PathBuf::from(path),
        None => deploy::find_source(Path::new(&dirs.root)).map_err(|e| e.to_string())?,
    };
    if fs::metadata(root.join("server").join("deploy.sh")).is_err() {
        return Err(format!(
            "{} does not contain server/deploy.sh",
            root.display()
        ));
    }
    let client = dial(dirs, &target)?;
    let sudo = target.privilege.mode == "sudo";
    let mut stdout = Vec::new();
    let mut stderr = Vec::new();
    let result = backup::restore_from(
        &client,
        dirs,
        &backup_server,
        &archive_path,
        &root,
        sudo,
        &mut stdout,
        &mut stderr,
    );
    if let Err(error) = result {
        let _ = client.close();
        return Err(error.to_string());
    }
    let fetched = fetch_profile_with(&client, dirs, &target);
    let _ = client.close();
    let fetched = fetched?;
    let mut log = stdout;
    log.extend_from_slice(&stderr);
    log.extend_from_slice(format!("{fetched}\n").as_bytes());
    let mut out = servers_value(dirs)?;
    out["message"] = json!(format!(
        "restored {} (sha256 {})\n{}",
        archive_path.display(),
        manifest.sha256,
        fetched
    ));
    out["log"] = json!(String::from_utf8_lossy(&log));
    Ok(out)
}

fn dns_account_dirs(dirs: &Dirs, id: &str) -> Result<Dirs, String> {
    if id == "cloudflare" {
        return Ok(Dirs {
            root: dirs.root.clone(),
        });
    }
    if valid_account_id(id) && read_account_meta(dirs, "dns", id).is_some() {
        Ok(Dirs {
            root: account_dir(dirs, "dns", id),
        })
    } else {
        Err(format!("unknown DNS account {id:?}"))
    }
}

fn dns_accounts_list(dirs: &Dirs) -> Result<Vec<Value>, String> {
    let mut accounts: Vec<Value> = Vec::new();
    let legacy = dns::status(dirs).map_err(|e| e.to_string())?;
    if legacy.configured {
        accounts.push(json!({
            "id": "cloudflare",
            "provider": "cloudflare",
            "label": "Cloudflare",
            "configured": true,
            "oauth": legacy.oauth,
            "zones": legacy.zones,
        }));
    }
    let root = dirs.root.join("accounts").join("dns");
    if root.is_dir() {
        let mut entries: Vec<PathBuf> = fs::read_dir(&root)
            .map_err(|e| e.to_string())?
            .filter_map(|entry| entry.ok().map(|e| e.path()))
            .filter(|path| path.is_dir())
            .collect();
        entries.sort();
        for path in entries {
            let Some(id) = path.file_name().and_then(|name| name.to_str()) else {
                continue;
            };
            let Some(meta) = read_account_meta(dirs, "dns", id) else {
                continue;
            };
            let Ok(acct_dirs) = dns_account_dirs(dirs, id) else {
                continue;
            };
            let Ok(status) = dns::status(&acct_dirs) else {
                continue;
            };
            if !status.configured {
                continue;
            }
            let provider = meta
                .get("provider")
                .and_then(Value::as_str)
                .unwrap_or("cloudflare");
            let label = meta.get("label").and_then(Value::as_str).unwrap_or(id);
            accounts.push(json!({
                "id": id,
                "provider": provider,
                "label": label,
                "configured": true,
                "oauth": status.oauth,
                "zones": status.zones,
            }));
        }
    }
    Ok(accounts)
}

fn dns_status(dirs: &Dirs, data: &Value) -> Result<Value, String> {
    let accounts = dns_accounts_list(dirs)?;
    let requested = optional_string(data, "account")
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty());
    let chosen = requested.or_else(|| {
        accounts
            .first()
            .and_then(|account| account.get("id"))
            .and_then(Value::as_str)
            .map(str::to_string)
    });
    let mut value = if let Some(id) = chosen {
        let acct_dirs = dns_account_dirs(dirs, &id)?;
        let status = dns::status(&acct_dirs).map_err(|e| e.to_string())?;
        let mut value = serde_json::to_value(status).map_err(|e| e.to_string())?;
        value["account"] = json!(id);
        value
    } else {
        let status = dns::status(dirs).map_err(|e| e.to_string())?;
        let mut value = serde_json::to_value(status).map_err(|e| e.to_string())?;
        value["account"] = Value::Null;
        value
    };
    value["accounts"] = json!(accounts);
    Ok(value)
}

fn dns_auth(dirs: &Dirs, data: &Value) -> Result<Value, String> {
    let provider = optional_string(data, "provider").unwrap_or_else(|| "cloudflare".into());
    if provider != "cloudflare" {
        return Err(format!(
            "unknown DNS provider {provider:?} (available: cloudflare)"
        ));
    }
    let token = string_field(data, "token")?;
    let requested_account = optional_string(data, "account")
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty());
    let label = optional_string(data, "label")
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty());
    let (account_id, acct_dirs, created) = if let Some(account) = requested_account {
        let acct_dirs = dns_account_dirs(dirs, &account)?;
        (account, acct_dirs, false)
    } else if label.is_some() {
        let id = next_account_id(dirs, "dns", &provider, &["cloudflare"]);
        let acct_dirs = Dirs {
            root: account_dir(dirs, "dns", &id),
        };
        (id, acct_dirs, true)
    } else {
        (
            "cloudflare".to_string(),
            Dirs {
                root: dirs.root.clone(),
            },
            false,
        )
    };
    let status = match optional_string(data, "domain").filter(|value| !value.trim().is_empty()) {
        Some(domain) => {
            let zone_id = optional_string(data, "zone_id");
            dns::auth_cloudflare(&acct_dirs, &domain, &token, zone_id.as_deref())
                .map_err(|e| e.to_string())?
        }
        None => dns::auth_cloudflare_token(&acct_dirs, &token).map_err(|e| e.to_string())?,
    };
    if created {
        let label = label.unwrap_or_else(|| "Cloudflare".into());
        write_account_meta(dirs, "dns", &account_id, &provider, &label)?;
    }
    let mut value = serde_json::to_value(status).map_err(|e| e.to_string())?;
    value["account"] = json!(account_id);
    value["accounts"] = json!(dns_accounts_list(dirs)?);
    value["message"] = json!("Cloudflare DNS config saved (mode 600)");
    Ok(value)
}

fn dns_logout(dirs: &Dirs, data: &Value) -> Result<Value, String> {
    let requested = optional_string(data, "account")
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty());
    if let Some(account) = requested {
        if account != "cloudflare" {
            if !valid_account_id(&account) {
                return Err(format!("invalid DNS account {account:?}"));
            }
            let dir = account_dir(dirs, "dns", &account);
            if dir.exists() {
                let meta = fs::symlink_metadata(&dir).map_err(|e| e.to_string())?;
                if !meta.file_type().is_dir() || meta.file_type().is_symlink() {
                    return Err(format!("DNS account path {account:?} is unsafe"));
                }
                fs::remove_dir_all(&dir).map_err(|e| e.to_string())?;
            }
            clear_server_dns_account(dirs, &account);
        } else {
            dns::logout(dirs).map_err(|e| e.to_string())?;
            clear_server_dns_account(dirs, "cloudflare");
        }
        let accounts = dns_accounts_list(dirs)?;
        return Ok(json!({
            "provider": "cloudflare",
            "account": account,
            "configured": false,
            "oauth": false,
            "zones": [],
            "accounts": accounts,
            "message": "Cloudflare connection removed from this device"
        }));
    }
    let status = dns::logout(dirs).map_err(|e| e.to_string())?;
    let mut value = serde_json::to_value(status).map_err(|e| e.to_string())?;
    value["accounts"] = json!(dns_accounts_list(dirs)?);
    value["message"] = json!("Cloudflare connection removed from this device");
    Ok(value)
}

struct PendingOAuth {
    code_verifier: String,
    state: String,
    account: Option<String>,
    label: Option<String>,
    started: Instant,
}

static PENDING_OAUTH: Mutex<Option<PendingOAuth>> = Mutex::new(None);
const OAUTH_PENDING_TTL: Duration = Duration::from_secs(600);

fn dns_oauth_begin(data: &Value) -> Result<Value, String> {
    let mut pending = PENDING_OAUTH
        .lock()
        .map_err(|_| "Cloudflare 登录状态不可用".to_string())?;
    if let Some(existing) = pending.as_ref()
        && existing.started.elapsed() < OAUTH_PENDING_TTL
    {
        return Err("Cloudflare 登录已在进行中".to_string());
    }
    let authorization = dns::oauth_begin().map_err(|error| error.to_string())?;
    let account = optional_string(data, "account")
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty());
    let label = optional_string(data, "label")
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty());
    *pending = Some(PendingOAuth {
        code_verifier: authorization.code_verifier,
        state: authorization.state,
        account,
        label,
        started: Instant::now(),
    });
    Ok(json!({
        "auth_url": authorization.auth_url,
        "redirect_uri": dns::CLOUDFLARE_OAUTH_REDIRECT_URI,
    }))
}

fn dns_oauth_cancel() -> Result<Value, String> {
    let mut pending = PENDING_OAUTH
        .lock()
        .map_err(|_| "Cloudflare 登录状态不可用".to_string())?;
    let cancelled = pending.take().is_some();
    Ok(json!({
        "cancelled": cancelled,
        "message": if cancelled {
            "Cloudflare login cancelled"
        } else {
            "No Cloudflare login in progress"
        },
    }))
}

fn dns_oauth_complete(dirs: &Dirs, data: &Value) -> Result<Value, String> {
    let callback_url = string_field(data, "callback_url")?;
    let pending = PENDING_OAUTH
        .lock()
        .map_err(|_| "Cloudflare 登录状态不可用".to_string())?
        .take()
        .ok_or_else(|| "没有进行中的 Cloudflare 登录，请重试".to_string())?;
    if pending.started.elapsed() >= OAUTH_PENDING_TTL {
        return Err("Cloudflare 登录超时，请重试".to_string());
    }
    let code = dns::oauth_callback_code(&callback_url, &pending.state)
        .map_err(|error| error.to_string())?;
    let mut exchange = json!({
        "code": code,
        "code_verifier": pending.code_verifier,
        "redirect_uri": dns::CLOUDFLARE_OAUTH_REDIRECT_URI,
        "client_id": dns::CLOUDFLARE_OAUTH_CLIENT_ID,
    });
    if let Some(account) = pending.account {
        exchange["account"] = json!(account);
    }
    if let Some(label) = pending.label {
        exchange["label"] = json!(label);
    }
    dns_oauth_exchange(dirs, &exchange)
}

fn dns_oauth_exchange(dirs: &Dirs, data: &Value) -> Result<Value, String> {
    let code = string_field(data, "code")?;
    let code_verifier = string_field(data, "code_verifier")?;
    let redirect_uri = string_field(data, "redirect_uri")?;
    let client_id = string_field(data, "client_id")?;
    let requested_account = optional_string(data, "account")
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty());
    let label = optional_string(data, "label")
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty());
    let (account_id, acct_dirs, created) = if let Some(account) = requested_account {
        let acct_dirs = dns_account_dirs(dirs, &account)?;
        (account, acct_dirs, false)
    } else if label.is_some() {
        let id = next_account_id(dirs, "dns", "cloudflare", &["cloudflare"]);
        let acct_dirs = Dirs {
            root: account_dir(dirs, "dns", &id),
        };
        (id, acct_dirs, true)
    } else {
        (
            "cloudflare".to_string(),
            Dirs {
                root: dirs.root.clone(),
            },
            false,
        )
    };
    let status = dns::oauth_exchange(&acct_dirs, &code, &code_verifier, &redirect_uri, &client_id)
        .map_err(|e| e.to_string())?;
    if created {
        write_account_meta(
            dirs,
            "dns",
            &account_id,
            "cloudflare",
            label.as_deref().unwrap_or("Cloudflare"),
        )?;
    }
    let mut value = serde_json::to_value(status).map_err(|e| e.to_string())?;
    value["account"] = json!(account_id);
    value["accounts"] = json!(dns_accounts_list(dirs)?);
    value["message"] = json!("Cloudflare OAuth connected (free DNS scopes; tokens stored locally)");
    Ok(value)
}

fn dns_records(dirs: &Dirs, data: &Value) -> Result<Value, String> {
    let host = string_field(data, "host")?;
    let account = optional_string(data, "account")
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty());
    let records = if let Some(account) = account {
        let acct_dirs = dns_account_dirs(dirs, &account)?;
        dns::records(&acct_dirs, &host).map_err(|e| e.to_string())?
    } else {
        dns::records(dirs, &host).map_err(|e| e.to_string())?
    };
    Ok(json!({"host": host, "records": records}))
}

fn dns_set(dirs: &Dirs, data: &Value) -> Result<Value, String> {
    require_confirm(data)?;
    let host = string_field(data, "host")?;
    let ip = string_field(data, "ip")?;
    let account = optional_string(data, "account")
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty());
    let applied = if let Some(account) = account.as_deref() {
        let acct_dirs = dns_account_dirs(dirs, account)?;
        dns::set_a(&acct_dirs, &host, &ip, true).map_err(|e| e.to_string())?
    } else {
        dns::set_a(dirs, &host, &ip, true).map_err(|e| e.to_string())?
    };
    if let Some(server) = optional_string(data, "server") {
        record_server_dns_account(dirs, &server, account.as_deref().unwrap_or("cloudflare"));
    }
    let mut value = serde_json::to_value(&applied).map_err(|e| e.to_string())?;
    if let Some(account) = account {
        value["account"] = json!(account);
    }
    value["message"] = json!(format!(
        "DNS {} {} -> {} (DNS-only; removed AAAA: {})",
        applied.action, applied.host, applied.ip, applied.removed_aaaa
    ));
    Ok(value)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quick_deploy_rejects_retired_protocols_before_ssh() {
        for profile in ["wireguard", "shadowsocks", "3", "4"] {
            let input = json!({"domain":"example.com","profile":profile});
            let out = call_json(
                "deploy.quick",
                &input.to_string(),
                "/tmp/easynet-mobile-test",
            );
            let result: Value = serde_json::from_str(&out).unwrap();
            assert_eq!(result["ok"], false);
            assert!(result["error"].as_str().unwrap().contains("profile"));
        }
    }

    #[test]
    fn unknown_method_returns_error_json() {
        let out = call_json("nope", "{}", "/tmp/easynet-mobile-test");
        let value: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(value["ok"], false);
        assert!(value["error"].as_str().unwrap().contains("unknown method"));
    }

    #[test]
    fn ops_status_methods_work_with_empty_state() {
        let dir = std::env::temp_dir().join(format!("easynet-mobile-ops-{}", std::process::id()));
        let path = dir.to_string_lossy().to_string();
        for (method, needle) in [
            ("cloud.status", "configured"),
            ("dns.status", "configured"),
            ("backup.list", "backups"),
        ] {
            let args = if method == "backup.list" {
                r#"{"id":"alpha"}"#
            } else {
                "{}"
            };
            let out = call_json(method, args, &path);
            let value: Value = serde_json::from_str(&out).unwrap();
            assert_eq!(value["ok"], true, "{method}: {out}");
            assert!(value["result"].get(needle).is_some(), "{method}: {out}");
        }
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn generate_key_and_quick_deploy_validation() {
        let dir =
            std::env::temp_dir().join(format!("easynet-mobile-keygen-{}", std::process::id()));
        let path = dir.to_string_lossy().to_string();
        let out = call_json("ssh.generate_key", "{}", &path);
        let value: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(value["ok"], true, "{out}");
        assert!(
            value["result"]["public_key"]
                .as_str()
                .unwrap()
                .starts_with("ssh-ed25519 ")
        );
        let stored = fs::read_to_string(dir.join("ssh").join("id_ed25519")).unwrap();
        assert!(stored.contains("BEGIN OPENSSH PRIVATE KEY"));
        let out = call_json("ssh.status", "{}", &path);
        let status: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(status["result"]["configured"], true);

        let out = call_json(
            "deploy.quick",
            r#"{"id":"alpha","domain":"bad domain"}"#,
            &path,
        );
        let failed: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(failed["ok"], false);

        let out = call_json("ssh.remove_key", "{}", &path);
        let removed: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(removed["ok"], true);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn access_domains_are_private_and_removed_with_server() {
        let dir =
            std::env::temp_dir().join(format!("easynet-mobile-domains-{}", std::process::id()));
        let path = dir.to_string_lossy().to_string();
        let dirs = Dirs::resolve(Some(&path)).unwrap();
        dirs.ensure_root().unwrap();
        record_access_domain(&dirs, "alpha", "edge.example.com").unwrap();
        assert_eq!(
            read_access_domains(&dirs).get("alpha").map(String::as_str),
            Some("edge.example.com")
        );
        let metadata = fs::metadata(dirs.root.join("state.db")).unwrap();
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(metadata.permissions().mode() & 0o777, 0o600);
        assert!(!access_domains_path(&dirs).exists());
        forget_access_domain(&dirs, "alpha");
        assert!(read_access_domains(&dirs).is_empty());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn profiles_bridge_lists_and_rejects_bad_imports() {
        let root = std::env::temp_dir().join(format!(
            "easynet-bridge-profiles-{}-{}",
            std::process::id(),
            now_unix_pub()
        ));
        fs::create_dir_all(&root).unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&root, fs::Permissions::from_mode(0o700)).unwrap();
        }
        let path = root.to_string_lossy().to_string();
        let listed: Value = serde_json::from_str(&call_json("profiles.list", "{}", &path)).unwrap();
        assert_eq!(listed["ok"], true);
        assert_eq!(listed["result"]["profiles"].as_array().unwrap().len(), 0);
        let bad: Value = serde_json::from_str(&call_json(
            "profiles.import",
            r#"{"url":"file:///etc/passwd"}"#,
            &path,
        ))
        .unwrap();
        assert_eq!(bad["ok"], false);
        let missing: Value =
            serde_json::from_str(&call_json("vpn.prepare", r#"{"id":"sub-deadbeef"}"#, &path))
                .unwrap();
        assert_eq!(missing["ok"], false);
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn routing_mode_is_persisted_validated_and_cleared_with_server() {
        let base = fs::canonicalize(std::env::temp_dir()).unwrap();
        let dir = base.join(format!("easynet-mobile-routing-{}", std::process::id()));
        let path = dir.to_string_lossy().to_string();
        let added: Value = serde_json::from_str(&call_json(
            "server.add",
            r#"{"id":"alpha","host":"127.0.0.1","port":1,"user":"root"}"#,
            &path,
        ))
        .unwrap();
        assert_eq!(added["ok"], true, "{added}");
        let listed: Value = serde_json::from_str(&call_json("servers.list", "{}", &path)).unwrap();
        assert_eq!(listed["result"]["servers"][0]["routing_mode"], "smart");

        let changed: Value = serde_json::from_str(&call_json(
            "routing.set",
            r#"{"id":"alpha","mode":"global"}"#,
            &path,
        ))
        .unwrap();
        assert_eq!(changed["ok"], true, "{changed}");
        assert_eq!(changed["result"]["servers"][0]["routing_mode"], "global");

        let invalid: Value = serde_json::from_str(&call_json(
            "routing.set",
            r#"{"id":"alpha","mode":"bogus"}"#,
            &path,
        ))
        .unwrap();
        assert_eq!(invalid["ok"], false);
        let unknown: Value = serde_json::from_str(&call_json(
            "routing.set",
            r#"{"id":"ghost","mode":"direct"}"#,
            &path,
        ))
        .unwrap();
        assert_eq!(unknown["ok"], false);

        let removed: Value =
            serde_json::from_str(&call_json("server.remove", r#"{"id":"alpha"}"#, &path)).unwrap();
        assert_eq!(removed["ok"], true, "{removed}");
        let _ = call_json(
            "server.add",
            r#"{"id":"alpha","host":"127.0.0.1","port":1,"user":"root"}"#,
            &path,
        );
        let relisted: Value =
            serde_json::from_str(&call_json("servers.list", "{}", &path)).unwrap();
        assert_eq!(relisted["result"]["servers"][0]["routing_mode"], "smart");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn routing_custom_rules_and_dns_are_validated_persisted_and_cleared() {
        let base = fs::canonicalize(std::env::temp_dir()).unwrap();
        let dir = base.join(format!("easynet-mobile-custom-{}", std::process::id()));
        let path = dir.to_string_lossy().to_string();
        let added: Value = serde_json::from_str(&call_json(
            "server.add",
            r#"{"id":"alpha","host":"127.0.0.1","port":1,"user":"root"}"#,
            &path,
        ))
        .unwrap();
        assert_eq!(added["ok"], true, "{added}");
        let listed: Value = serde_json::from_str(&call_json("servers.list", "{}", &path)).unwrap();
        assert_eq!(listed["result"]["servers"][0]["dns_mode"], "auto");
        assert_eq!(
            listed["result"]["servers"][0]["dns_remote_url"],
            "https://1.1.1.1/dns-query"
        );
        assert_eq!(listed["result"]["servers"][0]["custom_rules"], json!([]));

        let saved: Value = serde_json::from_str(&call_json(
            "routing.set_rules",
            r#"{"id":"alpha","rules":[{"kind":"domain_suffix","value":".Example.COM","action":"direct"},{"kind":"ip_cidr","value":"203.0.113.7","action":"proxy"}]}"#,
            &path,
        ))
        .unwrap();
        assert_eq!(saved["ok"], true, "{saved}");
        assert_eq!(
            saved["result"]["custom_rules"],
            json!([
                {"kind":"domain_suffix","value":"example.com","action":"direct"},
                {"kind":"ip_cidr","value":"203.0.113.7/32","action":"proxy"}
            ])
        );
        let invalid: Value = serde_json::from_str(&call_json(
            "routing.set_rules",
            r#"{"id":"alpha","rules":[{"kind":"ip_cidr","value":"203.0.113.7/33","action":"direct"}]}"#,
            &path,
        ))
        .unwrap();
        assert_eq!(invalid["ok"], false);
        let invalid_action: Value = serde_json::from_str(&call_json(
            "routing.set_rules",
            r#"{"id":"alpha","rules":[{"kind":"domain","value":"example.com","action":"bogus"}]}"#,
            &path,
        ))
        .unwrap();
        assert_eq!(invalid_action["ok"], false);

        let dns: Value = serde_json::from_str(&call_json(
            "routing.set_dns",
            r#"{"id":"alpha","mode":"fakeip","remote_url":"https://dns.google/dns-query"}"#,
            &path,
        ))
        .unwrap();
        assert_eq!(dns["ok"], true, "{dns}");
        assert_eq!(dns["result"]["dns_mode"], "fakeip");
        assert_eq!(
            dns["result"]["dns_remote_url"],
            "https://dns.google/dns-query"
        );
        let bad_dns: Value = serde_json::from_str(&call_json(
            "routing.set_dns",
            r#"{"id":"alpha","mode":"remote","remote_url":"http://1.1.1.1/dns-query"}"#,
            &path,
        ))
        .unwrap();
        assert_eq!(bad_dns["ok"], false);
        let bad_mode: Value = serde_json::from_str(&call_json(
            "routing.set_dns",
            r#"{"id":"alpha","mode":"bogus","remote_url":""}"#,
            &path,
        ))
        .unwrap();
        assert_eq!(bad_mode["ok"], false);

        let cleared: Value =
            serde_json::from_str(&call_json("server.remove", r#"{"id":"alpha"}"#, &path)).unwrap();
        assert_eq!(cleared["ok"], true, "{cleared}");
        let _ = call_json(
            "server.add",
            r#"{"id":"alpha","host":"127.0.0.1","port":1,"user":"root"}"#,
            &path,
        );
        let relisted: Value =
            serde_json::from_str(&call_json("servers.list", "{}", &path)).unwrap();
        assert_eq!(relisted["result"]["servers"][0]["custom_rules"], json!([]));
        assert_eq!(relisted["result"]["servers"][0]["dns_mode"], "auto");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn domain_is_recovered_from_existing_singbox_profile() {
        let dir = std::env::temp_dir().join(format!(
            "easynet-mobile-domain-profile-{}",
            std::process::id()
        ));
        let path = dir.to_string_lossy().to_string();
        let dirs = Dirs::resolve(Some(&path)).unwrap();
        dirs.ensure_root().unwrap();
        let config = json!({
            "outbounds": [
                {"type": "selector", "tag": "Proxy", "outbounds": ["hy2"]},
                {"type": "vless", "tag": "reality", "server": "203.0.113.10",
                 "tls": {"enabled": true, "server_name": "edge.example.com"}},
                {"type": "hysteria2", "tag": "hy2", "server": "edge.example.com"}
            ]
        });
        state::write_private(
            &dirs.profile("alpha").join("singbox"),
            config.to_string().as_bytes(),
        )
        .unwrap();
        assert_eq!(
            domain_from_profile(&dirs, "alpha").as_deref(),
            Some("edge.example.com")
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn prepare_refuses_unreachable_server() {
        let base = fs::canonicalize(std::env::temp_dir()).unwrap();
        let dir = base.join(format!("easynet-mobile-unreachable-{}", std::process::id()));
        let path = dir.to_string_lossy().to_string();
        let added: Value = serde_json::from_str(&call_json(
            "server.add",
            r#"{"id":"alpha","host":"127.0.0.1","port":1,"user":"root"}"#,
            &path,
        ))
        .unwrap();
        assert_eq!(added["ok"], true, "{added}");
        let dirs = Dirs::resolve(Some(&path)).unwrap();
        let config = json!({
            "outbounds": [
                {"type": "vless", "tag": "proxy", "server": "edge.example.com"}
            ]
        });
        state::write_private(
            &dirs.profile("alpha").join("singbox"),
            config.to_string().as_bytes(),
        )
        .unwrap();
        let prepared: Value =
            serde_json::from_str(&call_json("vpn.prepare", r#"{"id":"alpha"}"#, &path)).unwrap();
        assert_eq!(prepared["ok"], false, "{prepared}");
        let error = prepared["error"].as_str().unwrap();
        assert!(error.contains("当前无法连接"), "{error}");
        let _ = fs::remove_dir_all(&dir);
    }

    struct FakeCloudProvider {
        fail: bool,
    }

    impl Provider for FakeCloudProvider {
        fn name(&self) -> &'static str {
            "vultr"
        }
        fn plans(&self) -> Result<Vec<cloud::Plan>, cloud::CloudError> {
            Err(cloud::message("unused"))
        }
        fn regions(&self) -> Result<Vec<cloud::Region>, cloud::CloudError> {
            Err(cloud::message("unused"))
        }
        fn os_images(&self) -> Result<Vec<cloud::OsImage>, cloud::CloudError> {
            Err(cloud::message("unused"))
        }
        fn instances(&self) -> Result<Vec<cloud::CloudInstance>, cloud::CloudError> {
            if self.fail {
                Err(cloud::message("provider offline"))
            } else {
                Ok(Vec::new())
            }
        }
        fn ensure_ssh_key(
            &self,
            _name: &str,
            _public_key: &str,
        ) -> Result<String, cloud::CloudError> {
            Err(cloud::message("unused"))
        }
        fn create_instance(
            &self,
            _request: &CreateRequest,
        ) -> Result<cloud::CloudInstance, cloud::CloudError> {
            Err(cloud::message("unused"))
        }
        fn get_instance(
            &self,
            _id: &str,
        ) -> Result<Option<cloud::CloudInstance>, cloud::CloudError> {
            Err(cloud::message("unused"))
        }
        fn delete_instance(&self, _id: &str) -> Result<(), cloud::CloudError> {
            Err(cloud::message("unused"))
        }
        fn billing(&self) -> Result<cloud::ProviderBilling, cloud::CloudError> {
            Err(cloud::message("unused"))
        }
    }

    #[test]
    fn cloud_managed_reconcile_removes_missing_instances() {
        let base = fs::canonicalize(std::env::temp_dir()).unwrap();
        let dir = base.join(format!(
            "easynet-mobile-managed-reconcile-{}",
            std::process::id()
        ));
        let dirs = Dirs::resolve(Some(&dir.to_string_lossy())).unwrap();
        dirs.ensure_root().unwrap();
        let meta = CloudMeta {
            version: 1,
            provider: "vultr".into(),
            server: "ghost".into(),
            instance_id: "instance-gone".into(),
            label: "Ghost".into(),
            host: "203.0.113.10".into(),
            region: "sgp".into(),
            plan: "vc2-1c-0.5gb".into(),
            os_id: 1,
            monthly_usd: 3.5,
            hourly_usd: 0.005,
            created_unix: 1,
            account_id: None,
        };
        cloud::save_meta(&dirs, &meta).unwrap();
        record_access_domain(&dirs, "ghost", "edge.example.com").unwrap();
        let mut removed = Vec::new();
        let mut warnings = Vec::new();
        let kept = reconcile_managed_group(
            &dirs,
            &FakeCloudProvider { fail: false },
            vec![meta.clone()],
            &mut removed,
            &mut warnings,
        );
        assert!(kept.is_empty());
        assert!(warnings.is_empty(), "{warnings:?}");
        assert_eq!(removed.len(), 1);
        assert_eq!(removed[0]["server"], "ghost");
        assert!(cloud::load_meta(&dirs, "ghost").unwrap().is_none());
        assert!(!read_access_domains(&dirs).contains_key("ghost"));

        cloud::save_meta(&dirs, &meta).unwrap();
        record_access_domain(&dirs, "ghost", "edge.example.com").unwrap();
        let kept = reconcile_managed_group(
            &dirs,
            &FakeCloudProvider { fail: true },
            vec![meta],
            &mut removed,
            &mut warnings,
        );
        assert_eq!(kept.len(), 1);
        assert_eq!(warnings.len(), 1);
        assert!(cloud::load_meta(&dirs, "ghost").unwrap().is_some());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn cleanup_dns_skips_temporary_domains_and_uses_profile_fallback() {
        let base = fs::canonicalize(std::env::temp_dir()).unwrap();
        let dir = base.join(format!(
            "easynet-mobile-dns-cleanup-fallback-{}",
            std::process::id()
        ));
        let path = dir.to_string_lossy().to_string();
        let dirs = Dirs::resolve(Some(&path)).unwrap();
        dirs.ensure_root().unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&dirs.root, fs::Permissions::from_mode(0o700)).unwrap();
        }
        record_access_domain(&dirs, "temp", "203-0-113-10.sslip.io").unwrap();
        assert_eq!(cleanup_dns_for_server(&dirs, "temp"), "");
        let config = json!({
            "outbounds": [
                {"type": "vless", "tag": "proxy", "server": "edge.example.com"}
            ]
        });
        state::write_private(
            &dirs.profile("beta").join("singbox"),
            config.to_string().as_bytes(),
        )
        .unwrap();
        let note = cleanup_dns_for_server(&dirs, "beta");
        assert!(note.contains("edge.example.com"), "{note}");
        assert!(note.contains("no records to clean"), "{note}");
        // Missing inventory entry must still run DNS cleanup before clearing
        // stale domain/account bindings.
        record_access_domain(&dirs, "ghost", "edge.example.com").unwrap();
        record_server_dns_account(&dirs, "ghost", "cloudflare");
        let ghost_note = finalize_destroyed_server(&dirs, "ghost", "203.0.113.10").unwrap();
        assert!(ghost_note.contains("edge.example.com"), "{ghost_note}");
        assert!(ghost_note.contains("no records to clean"), "{ghost_note}");
        assert!(!read_access_domains(&dirs).contains_key("ghost"));
        assert_eq!(server_dns_account(&dirs, "ghost"), None);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn dns_cleanup_note_uses_persisted_server_domain() {
        let dir =
            std::env::temp_dir().join(format!("easynet-mobile-dns-cleanup-{}", std::process::id()));
        let path = dir.to_string_lossy().to_string();
        let dirs = Dirs::resolve(Some(&path)).unwrap();
        dirs.ensure_root().unwrap();
        record_access_domain(&dirs, "alpha", "edge.example.com").unwrap();
        let note = cleanup_dns_for_server(&dirs, "alpha");
        assert!(note.contains("edge.example.com"), "{note}");
        assert!(note.contains("no records to clean"), "{note}");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn cloud_accounts_support_multiple_same_provider_accounts() {
        let dir = std::env::temp_dir().join(format!(
            "easynet-mobile-cloud-accounts-{}",
            std::process::id()
        ));
        let path = dir.to_string_lossy().to_string();
        let legacy = call_json("cloud.auth", r#"{"provider":"vultr","key":"key-1"}"#, &path);
        let legacy: Value = serde_json::from_str(&legacy).unwrap();
        assert_eq!(legacy["ok"], true, "{legacy}");
        let added = call_json(
            "cloud.auth",
            r#"{"provider":"vultr","key":"key-2","label":"Vultr 2"}"#,
            &path,
        );
        let added: Value = serde_json::from_str(&added).unwrap();
        assert_eq!(added["ok"], true, "{added}");
        let account_id = added["result"]["account"].as_str().unwrap().to_string();
        assert_eq!(account_id, "vultr-2");
        let listed = call_json("cloud.accounts", "{}", &path);
        let listed: Value = serde_json::from_str(&listed).unwrap();
        assert_eq!(listed["ok"], true, "{listed}");
        let accounts = listed["result"]["accounts"].as_array().unwrap();
        assert_eq!(accounts.len(), 2);
        assert!(accounts.iter().any(|a| a["id"] == "vultr"));
        assert!(
            accounts
                .iter()
                .any(|a| a["id"] == "vultr-2" && a["label"] == "Vultr 2")
        );
        let key_file = dir.join("accounts/cloud/vultr-2/providers/vultr.key");
        assert_eq!(fs::read_to_string(&key_file).unwrap().trim(), "key-2");
        let status = call_json(
            "cloud.status",
            r#"{"provider":"vultr","account":"vultr-2"}"#,
            &path,
        );
        let status: Value = serde_json::from_str(&status).unwrap();
        assert_eq!(status["result"]["configured"], true);
        let removed = call_json(
            "cloud.logout",
            r#"{"provider":"vultr","account":"vultr-2"}"#,
            &path,
        );
        let removed: Value = serde_json::from_str(&removed).unwrap();
        assert_eq!(removed["ok"], true, "{removed}");
        let listed = call_json("cloud.accounts", "{}", &path);
        let listed: Value = serde_json::from_str(&listed).unwrap();
        assert_eq!(listed["result"]["accounts"].as_array().unwrap().len(), 1);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn dns_accounts_list_switch_and_logout() {
        let dir = std::env::temp_dir().join(format!(
            "easynet-mobile-dns-accounts-{}",
            std::process::id()
        ));
        let path = dir.to_string_lossy().to_string();
        let dirs = Dirs::resolve(Some(&path)).unwrap();
        dirs.ensure_root().unwrap();
        let config = |token: &str, zone: &str| {
            json!({
                "version": 1,
                "token": token,
                "zones": [{"domain": zone, "zone_id": "z1"}]
            })
        };
        state::write_private(
            &dirs.root.join("dns").join("cloudflare.json"),
            config("legacy-token", "example.com").to_string().as_bytes(),
        )
        .unwrap();
        let account_dir = dirs.root.join("accounts/dns/cloudflare-2");
        state::write_private(
            &account_dir.join("dns").join("cloudflare.json"),
            config("second-token", "alt.example.com")
                .to_string()
                .as_bytes(),
        )
        .unwrap();
        state::write_private(
            &account_dir.join("account.json"),
            json!({"version":1,"id":"cloudflare-2","provider":"cloudflare","label":"Cloudflare 2"})
                .to_string()
                .as_bytes(),
        )
        .unwrap();
        let status = call_json("dns.status", "{}", &path);
        let status: Value = serde_json::from_str(&status).unwrap();
        assert_eq!(status["ok"], true, "{status}");
        let accounts = status["result"]["accounts"].as_array().unwrap();
        assert_eq!(accounts.len(), 2);
        assert!(
            accounts
                .iter()
                .any(|a| a["id"] == "cloudflare-2" && a["label"] == "Cloudflare 2")
        );
        let second = call_json("dns.status", r#"{"account":"cloudflare-2"}"#, &path);
        let second: Value = serde_json::from_str(&second).unwrap();
        assert_eq!(second["result"]["account"], "cloudflare-2");
        assert_eq!(second["result"]["zones"][0]["domain"], "alt.example.com");
        let removed = call_json("dns.logout", r#"{"account":"cloudflare-2"}"#, &path);
        let removed: Value = serde_json::from_str(&removed).unwrap();
        assert_eq!(removed["ok"], true, "{removed}");
        assert!(!account_dir.exists());
        let status = call_json("dns.status", "{}", &path);
        let status: Value = serde_json::from_str(&status).unwrap();
        assert_eq!(status["result"]["accounts"].as_array().unwrap().len(), 1);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn rejects_path_traversal_in_accounts_backups_and_archives() {
        let dir = std::env::temp_dir().join(format!(
            "easynet-mobile-traversal-{}-{}",
            std::process::id(),
            now_unix_pub()
        ));
        let path = dir.to_string_lossy().to_string();
        let dirs = Dirs::resolve(Some(&path)).unwrap();
        dirs.ensure_root().unwrap();
        let victim = dir.join("victim");
        fs::create_dir_all(&victim).unwrap();
        fs::write(victim.join("keep.txt"), b"keep").unwrap();

        let out = call_json("dns.logout", r#"{"account":"../../victim"}"#, &path);
        let value: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(value["ok"], false, "{out}");
        assert!(
            victim.join("keep.txt").is_file(),
            "traversal deleted victim"
        );

        let out = call_json(
            "cloud.status",
            r#"{"provider":"vultr","account":"../../victim"}"#,
            &path,
        );
        let value: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(value["ok"], false, "{out}");

        let out = call_json("backup.list", r#"{"id":"../../victim"}"#, &path);
        let value: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(value["ok"], false, "{out}");

        let out = call_json(
            "backup.restore",
            r#"{"id":"alpha","backup_server":"../victim","confirmed":true}"#,
            &path,
        );
        let value: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(value["ok"], false, "{out}");

        let out = call_json(
            "backup.restore",
            r#"{"id":"alpha","archive":"/tmp/anything.tar.gz","confirmed":true}"#,
            &path,
        );
        let value: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(value["ok"], false, "{out}");
        assert!(victim.join("keep.txt").is_file());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn invalid_args_returns_error_json() {
        let out = call_json("servers.list", "not-json", "/tmp/easynet-mobile-test");
        let value: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(value["ok"], false);
        assert!(value["error"].as_str().unwrap().contains("invalid args"));
    }

    #[test]
    fn dns_oauth_begin_and_complete_validate_flow_state() {
        let begun = call_json(
            "dns.oauth_begin",
            r#"{"label":"Work"}"#,
            "/tmp/easynet-oauth-test",
        );
        let begun: Value = serde_json::from_str(&begun).unwrap();
        assert_eq!(begun["ok"], true, "{begun}");
        let auth_url = begun["result"]["auth_url"].as_str().unwrap();
        assert!(auth_url.contains("client_id=b01f9c9d743547bf7c6385ca45fa8af2"));
        assert!(auth_url.contains("code_challenge_method=S256"));
        assert_eq!(
            begun["result"]["redirect_uri"],
            "http://127.0.0.1:52731/oauth/cloudflare"
        );
        let duplicate = call_json("dns.oauth_begin", "{}", "/tmp/easynet-oauth-test");
        let duplicate: Value = serde_json::from_str(&duplicate).unwrap();
        assert_eq!(duplicate["ok"], false);
        assert!(duplicate["error"].as_str().unwrap().contains("已在进行中"));
        let wrong_state = call_json(
            "dns.oauth_complete",
            r#"{"callback_url":"http://127.0.0.1:52731/oauth/cloudflare?code=abc&state=wrong"}"#,
            "/tmp/easynet-oauth-test",
        );
        let wrong_state: Value = serde_json::from_str(&wrong_state).unwrap();
        assert_eq!(wrong_state["ok"], false);
        assert!(wrong_state["error"].as_str().unwrap().contains("state"));
        let missing = call_json(
            "dns.oauth_complete",
            r#"{"callback_url":"http://127.0.0.1:52731/oauth/cloudflare?code=abc&state=x"}"#,
            "/tmp/easynet-oauth-test",
        );
        let missing: Value = serde_json::from_str(&missing).unwrap();
        assert_eq!(missing["ok"], false);
        assert!(missing["error"].as_str().unwrap().contains("没有进行中"));
        let restarted = call_json("dns.oauth_begin", "{}", "/tmp/easynet-oauth-test");
        let restarted: Value = serde_json::from_str(&restarted).unwrap();
        assert_eq!(restarted["ok"], true, "{restarted}");
        let cancelled = call_json("dns.oauth_cancel", "{}", "/tmp/easynet-oauth-test");
        let cancelled: Value = serde_json::from_str(&cancelled).unwrap();
        assert_eq!(cancelled["ok"], true, "{cancelled}");
        assert_eq!(cancelled["result"]["cancelled"], true);
        let after_cancel = call_json("dns.oauth_begin", "{}", "/tmp/easynet-oauth-test");
        let after_cancel: Value = serde_json::from_str(&after_cancel).unwrap();
        assert_eq!(after_cancel["ok"], true, "{after_cancel}");
        let cleanup = call_json("dns.oauth_cancel", "{}", "/tmp/easynet-oauth-test");
        assert_eq!(serde_json::from_str::<Value>(&cleanup).unwrap()["ok"], true);
    }
}
