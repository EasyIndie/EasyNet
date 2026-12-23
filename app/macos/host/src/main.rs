//! EasyNet macOS host:
//! NSH TSX UI embedded with `nsh-platform-macos` `AppView`, Rust core from
//! `easynet-core` for inventory/SSH/deploy/profile/engine, and the Apple
//! Network Extension Packet Tunnel (same implementation as iOS) for VPN.

use std::{
    env,
    ffi::{CStr, CString, c_char, c_int},
    fs,
    io::{Read, Write},
    net::TcpStream,
    path::PathBuf,
    process::ExitCode,
    sync::{
        Arc, Mutex, OnceLock,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::{Duration, Instant},
};

use easynet_core::state::{self, Dirs};
use nsh_engine::HostChannel;
use nsh_platform_macos::{AppOptions, AppSource, AssetBase, Bundle, run_app, set_ui_sets};
use serde_json::{Map, Value, json};

unsafe extern "C" {
    fn easynet_menu_init(action: extern "C" fn(*const c_char, *const c_char, *const c_char));
    fn easynet_menu_update(model_json: *const c_char);
    fn easynet_app_show_window();
    fn easynet_save_file(name: *const c_char, bytes: *const u8, len: usize) -> c_int;
    fn easynet_clipboard_set(text: *const c_char) -> c_int;
    fn easynet_oauth_present(auth_url: *const c_char, redirect_uri: *const c_char) -> *mut c_char;
    fn easynet_qr_scan() -> *mut c_char;
    fn easynet_ne_initialize();
    fn easynet_ne_payload() -> *mut c_char;
    fn easynet_ne_traffic() -> *mut c_char;
    fn easynet_ne_on_demand() -> *mut c_char;
    fn easynet_ne_set_on_demand(enabled: c_int) -> *mut c_char;
    fn easynet_ne_start(config: *const c_char, server: *const c_char, rule_sets: *const c_char) -> *mut c_char;
    fn easynet_ne_stop() -> *mut c_char;
    fn easynet_ne_free(value: *mut c_char);
}

fn ne_value(pointer: *mut c_char) -> Value {
    if pointer.is_null() {
        return serde_json::json!({
            "status": "error",
            "mode": "tun",
            "detail": "Network Extension bridge returned no response",
            "server": null,
        });
    }
    let text = unsafe { CStr::from_ptr(pointer) }
        .to_string_lossy()
        .to_string();
    unsafe { easynet_ne_free(pointer) };
    serde_json::from_str(&text).unwrap_or_else(|error| {
        serde_json::json!({
            "status": "error",
            "mode": "tun",
            "detail": format!("invalid Network Extension response: {error}"),
            "server": null,
        })
    })
}

fn take_json(pointer: *mut c_char) -> Value {
    if pointer.is_null() {
        return json!({"ok": false, "error": "UI bridge returned no response"});
    }
    let text = unsafe { CStr::from_ptr(pointer) }
        .to_string_lossy()
        .to_string();
    unsafe { easynet_ne_free(pointer) };
    serde_json::from_str(&text).unwrap_or_else(
        |error| json!({"ok": false, "error": format!("invalid UI response: {error}")}),
    )
}

fn ne_payload() -> Value {
    ne_value(unsafe { easynet_ne_payload() })
}

fn ne_traffic() -> Value {
    ne_value(unsafe { easynet_ne_traffic() })
}

fn ne_on_demand() -> Value {
    ne_value(unsafe { easynet_ne_on_demand() })
}

fn ne_set_on_demand(enabled: bool) -> Value {
    ne_value(unsafe { easynet_ne_set_on_demand(if enabled { 1 } else { 0 }) })
}

fn macos_device_payload(on_demand: &Value) -> Value {
    let enabled = on_demand
        .get("enabled")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    json!({
        "platform": "macos",
        "app_split": {"supported": false, "reason": "macos_managed_only"},
        "on_demand": {"supported": true, "enabled": enabled},
        "shortcuts": {"supported": false, "mode": "menu_bar"},
        "proxy": {"supported": false, "mode": "cli", "hint": "desktop_cli_only"},
    })
}

fn ne_start(config: &str, server: &str, rule_sets_json: &str) -> Value {
    let Ok(config) = CString::new(config) else {
        return serde_json::json!({
            "status": "error",
            "mode": "tun",
            "detail": "VPN config contains NUL byte",
            "server": null,
        });
    };
    let Ok(server) = CString::new(server) else {
        return serde_json::json!({
            "status": "error",
            "mode": "tun",
            "detail": "server id contains NUL byte",
            "server": null,
        });
    };
    let Ok(rule_sets) = CString::new(rule_sets_json) else {
        return serde_json::json!({
            "status": "error",
            "mode": "tun",
            "detail": "rule sets contain NUL byte",
            "server": null,
        });
    };
    ne_value(unsafe { easynet_ne_start(config.as_ptr(), server.as_ptr(), rule_sets.as_ptr()) })
}

fn ne_stop() -> Value {
    ne_value(unsafe { easynet_ne_stop() })
}

struct MenuRuntime {
    state: Arc<CoreState>,
    events: HostChannel,
}

static MENU_RUNTIME: OnceLock<MenuRuntime> = OnceLock::new();
static MENU_SELECTED_SERVER: Mutex<Option<String>> = Mutex::new(None);

fn cancel_pending_oauth(state_dir: &str) {
    let _ = easynet_mobile_bridge::call_json("dns.oauth_cancel", "{}", state_dir);
}

fn last_server_path(state: &CoreState) -> PathBuf {
    state.dirs.root.join("macos-last-server")
}

fn remember_last_server(state: &CoreState, id: &str) {
    if id.is_empty() {
        return;
    }
    let _ = fs::write(last_server_path(state), format!("{id}\n"));
}

fn last_server(state: &CoreState) -> Option<String> {
    fs::read_to_string(last_server_path(state))
        .ok()
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
}

fn bridge_result(response: &str) -> Option<Value> {
    let value: Value = serde_json::from_str(response).ok()?;
    if value.get("ok").and_then(Value::as_bool) == Some(true) {
        value.get("result").cloned()
    } else {
        None
    }
}

fn load_menu_servers(state: &CoreState) -> Vec<Value> {
    let response = easynet_mobile_bridge::call_json("servers.list", "{}", &state.state_dir());
    bridge_result(&response)
        .and_then(|result| result.get("servers").and_then(Value::as_array).cloned())
        .unwrap_or_default()
}

fn load_menu_profiles(state: &CoreState) -> Vec<Value> {
    let response = easynet_mobile_bridge::call_json("profiles.list", "{}", &state.state_dir());
    bridge_result(&response)
        .and_then(|result| result.get("profiles").and_then(Value::as_array).cloned())
        .unwrap_or_default()
}

fn profile_title(profile: &Value) -> String {
    let raw = profile
        .get("name")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_string)
        .or_else(|| {
            profile
                .get("id")
                .and_then(Value::as_str)
                .map(str::to_string)
        })
        .unwrap_or_default();
    let trimmed = raw
        .strip_prefix("订阅 · ")
        .or_else(|| raw.strip_prefix("订阅·"))
        .or_else(|| raw.strip_prefix("Subscription · "))
        .or_else(|| raw.strip_prefix("Subscription·"))
        .unwrap_or(&raw);
    trimmed.trim().to_string()
}

fn has_flag_emoji(text: &str) -> bool {
    let chars: Vec<char> = text.chars().collect();
    chars.windows(2).any(|pair| {
        (0x1F1E6..=0x1F1FF).contains(&(pair[0] as u32))
            && (0x1F1E6..=0x1F1FF).contains(&(pair[1] as u32))
    })
}

fn flag_from_country_code(code: &str) -> Option<String> {
    let code = code.trim();
    if code.len() != 2 || !code.chars().all(|ch| ch.is_ascii_alphabetic()) {
        return None;
    }
    let upper = code.to_ascii_uppercase();
    let mut chars = upper.chars();
    let first = chars.next()?;
    let second = chars.next()?;
    let flag: String = [
        0x1F1E6u32 + (first as u32 - 'A' as u32),
        0x1F1E6u32 + (second as u32 - 'A' as u32),
    ]
    .into_iter()
    .filter_map(char::from_u32)
    .collect();
    Some(flag)
}

fn node_display_name(node: &Value) -> String {
    let raw = node
        .get("name")
        .and_then(Value::as_str)
        .or_else(|| node.get("id").and_then(Value::as_str))
        .unwrap_or("")
        .trim()
        .to_string();
    if raw.is_empty() || has_flag_emoji(&raw) {
        return raw;
    }
    let flag = node
        .get("country_code")
        .and_then(Value::as_str)
        .and_then(flag_from_country_code);
    match flag {
        Some(flag) => format!("{flag} {raw}"),
        None => raw,
    }
}

fn profile_node(profile: &Value) -> String {
    let selected_id = profile
        .get("selected_node_id")
        .and_then(Value::as_str)
        .unwrap_or("");
    if let Some(node) = profile
        .get("nodes")
        .and_then(Value::as_array)
        .and_then(|nodes| {
            nodes
                .iter()
                .find(|node| node.get("id").and_then(Value::as_str) == Some(selected_id))
        })
    {
        return node_display_name(node);
    }
    profile
        .get("selected_node_name")
        .and_then(Value::as_str)
        .map(str::to_string)
        .unwrap_or_default()
}

fn profile_has_nodes(profile: &Value) -> bool {
    profile
        .get("supported_node_count")
        .and_then(Value::as_u64)
        .unwrap_or(0)
        > 0
}

fn target_info(id: &str, servers: &[Value], profiles: &[Value]) -> Option<Value> {
    if let Some(profile) = profiles
        .iter()
        .find(|profile| profile.get("id").and_then(Value::as_str) == Some(id))
    {
        return Some(json!({
            "id": id,
            "title": profile_title(profile),
            "node": profile_node(profile),
            "kind": "profile",
        }));
    }
    if let Some(server) = servers
        .iter()
        .find(|server| server.get("id").and_then(Value::as_str) == Some(id))
    {
        return Some(json!({
            "id": id,
            "title": id,
            "node": "",
            "kind": "server",
            "subtitle": server.get("host").and_then(Value::as_str).unwrap_or(""),
        }));
    }
    None
}

fn target_exists(id: &str, servers: &[Value], profiles: &[Value]) -> bool {
    target_info(id, servers, profiles).is_some()
}

fn selectable_target(servers: &[Value], profiles: &[Value]) -> Option<String> {
    if let Some(server) = servers
        .iter()
        .find(|server| server.get("profile_fetched").and_then(Value::as_bool) == Some(true))
    {
        return server.get("id").and_then(Value::as_str).map(str::to_string);
    }
    if let Some(server) = servers.first() {
        return server.get("id").and_then(Value::as_str).map(str::to_string);
    }
    if let Some(profile) = profiles.iter().find(|profile| profile_has_nodes(profile)) {
        return profile
            .get("id")
            .and_then(Value::as_str)
            .map(str::to_string);
    }
    profiles.first().and_then(|profile| {
        profile
            .get("id")
            .and_then(Value::as_str)
            .map(str::to_string)
    })
}

fn primary_target_id(
    state: &CoreState,
    payload: &Value,
    servers: &[Value],
    profiles: &[Value],
) -> Option<String> {
    let status = payload
        .get("status")
        .and_then(Value::as_str)
        .unwrap_or("disconnected");
    if matches!(status, "connected" | "connecting" | "disconnecting")
        && let Some(id) = payload.get("server").and_then(Value::as_str)
    {
        return Some(id.to_string());
    }
    if let Ok(selected) = MENU_SELECTED_SERVER.lock()
        && let Some(id) = selected.as_deref()
        && target_exists(id, servers, profiles)
    {
        return Some(id.to_string());
    }
    if let Some(id) = last_server(state)
        && target_exists(&id, servers, profiles)
    {
        return Some(id);
    }
    selectable_target(servers, profiles)
}

fn build_menu_model(state: &CoreState, payload: &Value) -> Value {
    let servers = load_menu_servers(state);
    let profiles = load_menu_profiles(state);
    let status = payload
        .get("status")
        .and_then(Value::as_str)
        .unwrap_or("disconnected");
    let detail = payload.get("detail").and_then(Value::as_str).unwrap_or("");
    let active_id = if matches!(status, "connected" | "connecting" | "disconnecting") {
        payload.get("server").and_then(Value::as_str)
    } else {
        None
    };
    let selected_ui = MENU_SELECTED_SERVER
        .lock()
        .ok()
        .and_then(|value| value.clone());
    let primary_id = primary_target_id(state, payload, &servers, &profiles);
    let active = active_id.and_then(|id| target_info(id, &servers, &profiles));
    let selected = primary_id
        .as_deref()
        .and_then(|id| target_info(id, &servers, &profiles));

    let server_items: Vec<Value> = servers
        .iter()
        .map(|server| {
            let id = server.get("id").and_then(Value::as_str).unwrap_or("");
            let host = server.get("host").and_then(Value::as_str).unwrap_or("");
            json!({
                "id": id,
                "title": id,
                "subtitle": host,
                "ready": server.get("profile_fetched").and_then(Value::as_bool).unwrap_or(false),
                "active": active_id == Some(id),
                "selected": selected_ui.as_deref() == Some(id)
                    || primary_id.as_deref() == Some(id),
            })
        })
        .collect();

    let profile_items: Vec<Value> = profiles
        .iter()
        .map(|profile| {
            let id = profile.get("id").and_then(Value::as_str).unwrap_or("");
            let selected_node_id = profile
                .get("selected_node_id")
                .and_then(Value::as_str)
                .unwrap_or("");
            let nodes: Vec<Value> = profile
                .get("nodes")
                .and_then(Value::as_array)
                .map(|nodes| {
                    nodes
                        .iter()
                        .filter(|node| {
                            node.get("supported").and_then(Value::as_bool) != Some(false)
                        })
                        .map(|node| {
                            let node_id = node.get("id").and_then(Value::as_str).unwrap_or("");
                            json!({
                                "id": node_id,
                                "name": node_display_name(node),
                                "selected": node_id == selected_node_id,
                            })
                        })
                        .collect()
                })
                .unwrap_or_default();
            json!({
                "id": id,
                "title": profile_title(profile),
                "node": profile_node(profile),
                "node_id": selected_node_id,
                "active": active_id == Some(id),
                "nodes": nodes,
            })
        })
        .collect();

    json!({
        "status": status,
        "detail": detail,
        "busy": status == "connecting" || status == "disconnecting",
        "active": active,
        "selected": selected,
        "servers": server_items,
        "profiles": profile_items,
    })
}

fn menu_refresh(state: &CoreState, payload: &Value) {
    let model = build_menu_model(state, payload);
    let Ok(model_json) = CString::new(model.to_string()) else {
        return;
    };
    unsafe {
        easynet_menu_update(model_json.as_ptr());
    }
}

fn menu_refresh_current(state: &CoreState) {
    let payload = state.vpn_payload();
    menu_refresh(state, &payload);
}

fn connect_menu_target(state: &CoreState, events: &HostChannel, id: &str) {
    remember_last_server(state, id);
    let _ = events.send("menu.target", json!({"id": id}));
    let payload = state.connect(id);
    let _ = events.send("vpn.status", payload.clone());
    menu_refresh(state, &payload);
}

extern "C" fn menu_action_callback(
    action: *const c_char,
    arg1: *const c_char,
    arg2: *const c_char,
) {
    let Some(runtime) = MENU_RUNTIME.get() else {
        return;
    };
    let action = unsafe { CStr::from_ptr(action) }
        .to_string_lossy()
        .to_string();
    let arg1 = unsafe { CStr::from_ptr(arg1) }
        .to_string_lossy()
        .to_string();
    let arg2 = unsafe { CStr::from_ptr(arg2) }
        .to_string_lossy()
        .to_string();
    let state = Arc::clone(&runtime.state);
    let events = runtime.events.clone();
    thread::spawn(move || match action.as_str() {
        "toggle" => {
            let current = state.vpn_payload();
            let status = current
                .get("status")
                .and_then(Value::as_str)
                .unwrap_or("disconnected");
            if matches!(status, "connected" | "connecting" | "disconnecting") {
                let payload = state.disconnect();
                let _ = events.send("vpn.status", payload.clone());
                menu_refresh(&state, &payload);
                return;
            }
            let servers = load_menu_servers(&state);
            let profiles = load_menu_profiles(&state);
            let Some(id) = primary_target_id(&state, &current, &servers, &profiles) else {
                unsafe { easynet_app_show_window() };
                return;
            };
            connect_menu_target(&state, &events, &id);
        }
        "connect" => {
            if arg1.is_empty() {
                return;
            }
            let current = state.vpn_payload();
            let status = current
                .get("status")
                .and_then(Value::as_str)
                .unwrap_or("disconnected");
            if matches!(status, "connected" | "connecting" | "disconnecting")
                && current.get("server").and_then(Value::as_str) == Some(arg1.as_str())
            {
                let payload = state.disconnect();
                let _ = events.send("vpn.status", payload.clone());
                menu_refresh(&state, &payload);
                return;
            }
            let servers = load_menu_servers(&state);
            let profiles = load_menu_profiles(&state);
            if !target_exists(&arg1, &servers, &profiles) {
                menu_refresh(&state, &current);
                return;
            }
            connect_menu_target(&state, &events, &arg1);
        }
        "disconnect" => {
            let payload = state.disconnect();
            let _ = events.send("vpn.status", payload.clone());
            menu_refresh(&state, &payload);
        }
        "toggle_node" | "select_node" => {
            if arg1.is_empty() || arg2.is_empty() {
                return;
            }
            let current = state.vpn_payload();
            let status = current
                .get("status")
                .and_then(Value::as_str)
                .unwrap_or("disconnected");
            let active_status = matches!(status, "connected" | "connecting" | "disconnecting");
            let profiles = load_menu_profiles(&state);
            let selected_node_id = profiles
                .iter()
                .find(|profile| profile.get("id").and_then(Value::as_str) == Some(arg1.as_str()))
                .and_then(|profile| profile.get("selected_node_id").and_then(Value::as_str))
                .unwrap_or("");
            // Clicking the currently connected node toggles the connection off.
            if active_status
                && current.get("server").and_then(Value::as_str) == Some(arg1.as_str())
                && selected_node_id == arg2
            {
                let payload = state.disconnect();
                let _ = events.send("vpn.status", payload.clone());
                menu_refresh(&state, &payload);
                return;
            }
            let args = json!({"id": arg1, "node_id": arg2}).to_string();
            let response =
                easynet_mobile_bridge::call_json("profiles.select_node", &args, &state.state_dir());
            if bridge_result(&response).is_some() {
                let _ = events.send("profiles.updated", json!({}));
                // Directly switch node/target in both connected and disconnected
                // states; `connect` stops any old tunnel first.
                connect_menu_target(&state, &events, &arg1);
            } else {
                menu_refresh(&state, &current);
            }
        }
        "show" => unsafe { easynet_app_show_window() },
        "quit" => nsh_platform_macos::quit_app(),
        _ => {}
    });
}

fn resource_dir() -> Option<PathBuf> {
    let exe = env::current_exe().ok()?;
    let resources = exe.parent()?.parent()?.join("Resources");
    resources.is_dir().then_some(resources)
}

struct Args {
    state_dir: Option<String>,
    mode: String,
    bundle_dir: PathBuf,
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
            source_dir,
            selftest,
            selftest_server,
            selftest_deploy_env,
            http_check,
            background,
        }
    }
}

struct CoreState {
    dirs: Dirs,
    mode: String,
    source_dir: PathBuf,
}

impl CoreState {
    fn state_dir(&self) -> String {
        self.dirs.root.to_string_lossy().to_string()
    }

    fn vpn_payload(&self) -> Value {
        let mut payload = ne_payload();
        payload["mode"] = serde_json::json!("tun");
        payload
    }

    fn connect(&self, id: &str) -> Value {
        let prepared = (|| -> Result<(String, String), String> {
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
            let result = value
                .get("result")
                .ok_or_else(|| "EasyNet core returned an empty VPN response".to_string())?;
            let config = result
                .get("config")
                .and_then(Value::as_str)
                .map(str::to_string)
                .ok_or_else(|| "EasyNet core returned an empty VPN config".to_string())?;
            let rule_sets = result
                .get("rule_sets")
                .cloned()
                .unwrap_or_else(|| json!({}));
            let rule_sets_json =
                serde_json::to_string(&rule_sets).map_err(|error| error.to_string())?;
            Ok((config, rule_sets_json))
        })();
        let (config_text, rule_sets_json) = match prepared {
            Ok(prepared) => prepared,
            Err(error) => {
                let _ = ne_stop();
                let mut payload = self.vpn_payload();
                payload["status"] = json!("error");
                payload["detail"] = json!(error);
                payload["server"] = Value::Null;
                return payload;
            }
        };
        let mut payload = ne_start(&config_text, id, &rule_sets_json);
        payload["mode"] = json!("tun");
        payload
    }

    fn disconnect(&self) -> Value {
        let mut payload = ne_stop();
        payload["mode"] = json!("tun");
        payload
    }
}

struct DeployLogBatcher {
    events: HostChannel,
    server: String,
    pending: String,
    last_flush: Instant,
}

impl DeployLogBatcher {
    fn new(events: HostChannel, server: String) -> Self {
        Self {
            events,
            server,
            pending: String::new(),
            last_flush: Instant::now(),
        }
    }

    fn push(&mut self, chunk: &str) {
        self.pending.push_str(chunk);
        if self.pending.len() >= 16_000
            || (self.pending.contains('\n')
                && self.last_flush.elapsed() >= Duration::from_millis(60))
        {
            self.flush();
        }
    }

    fn flush(&mut self) {
        if self.pending.is_empty() {
            return;
        }
        let text = std::mem::take(&mut self.pending);
        let _ = self
            .events
            .send("deploy.log", json!({"server": self.server, "text": text}));
        self.last_flush = Instant::now();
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
        source_dir: args.source_dir.clone(),
    });
    unsafe {
        easynet_ne_initialize();
    }
    let mut options = AppOptions {
        title: "EasyNet".into(),
        size: (820, 880),
        background: args.background || args.selftest,
        asset_base: Some(AssetBase::Directory(bundle_dir.join("assets"))),
        ..AppOptions::default()
    };
    let host = options.host.clone();
    host.set_params(Map::from_iter([
        ("host".to_string(), json!("macos-ne")),
        ("mode".to_string(), json!("tun")),
        (
            "state_dir".to_string(),
            json!(state.dirs.root.display().to_string()),
        ),
        (
            "source_dir".to_string(),
            json!(state.source_dir.display().to_string()),
        ),
        ("cloudflare_oauth".to_string(), json!("1")),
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
                "host": "macos-ne",
                "mode": state.mode,
                "state_dir": state.state_dir(),
                "source_dir": state.source_dir.display().to_string(),
                "locale": std::env::var("LC_ALL")
                    .or_else(|_| std::env::var("LANG"))
                    .unwrap_or_else(|_| "en_US.UTF-8".to_string()),
                "cloudflare_oauth": "1",
                "vpn": state.vpn_payload(),
            });
            call.resolve(info);
        });
    }
    {
        host.handle("file.save", move |call| {
            let name = call
                .data()
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or_default();
            let text = call
                .data()
                .get("text")
                .and_then(Value::as_str)
                .unwrap_or_default();
            if name.is_empty() || name.contains('/') || text.is_empty() {
                call.reject("invalid document".to_string());
                return;
            }
            let Ok(name) = CString::new(name) else {
                call.reject("invalid filename".to_string());
                return;
            };
            let result = unsafe { easynet_save_file(name.as_ptr(), text.as_ptr(), text.len()) };
            if result < 0 {
                call.reject("无法保存，请使用新文件名".to_string())
            } else {
                call.resolve(json!({"saved":result==1}))
            }
        });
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
            let Ok(text) = CString::new(text) else {
                call.reject("clipboard text contains NUL byte".to_string());
                return;
            };
            if unsafe { easynet_clipboard_set(text.as_ptr()) } == 1 {
                call.resolve(json!({"message": "copied"}));
            } else {
                call.reject("无法写入剪贴板".to_string());
            }
        });
    }
    {
        host.handle("qr.scan", move |call| {
            thread::spawn(move || {
                let result = take_json(unsafe { easynet_qr_scan() });
                if result.get("ok").and_then(Value::as_bool) == Some(true) {
                    let text = result
                        .get("text")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .trim()
                        .to_string();
                    if text.is_empty() {
                        call.reject("二维码内容为空".to_string());
                    } else {
                        call.resolve(json!({"text": text}));
                    }
                } else {
                    call.reject(
                        result
                            .get("error")
                            .and_then(Value::as_str)
                            .unwrap_or("无法扫描二维码")
                            .to_string(),
                    );
                }
            });
        });
    }
    {
        let state = Arc::clone(&state);
        host.handle("dns.oauth_login", move |call| {
            let state = Arc::clone(&state);
            let data = call.data().clone();
            thread::spawn(move || {
                let begin_args = if data.is_null() {
                    "{}".to_string()
                } else {
                    data.to_string()
                };
                let begun = easynet_mobile_bridge::call_json(
                    "dns.oauth_begin",
                    &begin_args,
                    &state.state_dir(),
                );
                let begun: Value = match serde_json::from_str::<Value>(&begun) {
                    Ok(value) if value.get("ok").and_then(Value::as_bool) == Some(true) => {
                        value.get("result").cloned().unwrap_or(Value::Null)
                    }
                    Ok(value) => {
                        call.reject(
                            value
                                .get("error")
                                .and_then(Value::as_str)
                                .unwrap_or("Cloudflare 登录失败")
                                .to_string(),
                        );
                        return;
                    }
                    Err(error) => {
                        call.reject(format!("Cloudflare 登录结果无效: {error}"));
                        return;
                    }
                };
                let auth_url = begun
                    .get("auth_url")
                    .and_then(Value::as_str)
                    .unwrap_or_default();
                let redirect_uri = begun
                    .get("redirect_uri")
                    .and_then(Value::as_str)
                    .unwrap_or_default();
                if auth_url.is_empty() || redirect_uri.is_empty() {
                    cancel_pending_oauth(&state.state_dir());
                    call.reject("无法生成 Cloudflare 登录地址".to_string());
                    return;
                }
                let (auth_c, redirect_c) =
                    match (CString::new(auth_url), CString::new(redirect_uri)) {
                        (Ok(auth_c), Ok(redirect_c)) => (auth_c, redirect_c),
                        _ => {
                            cancel_pending_oauth(&state.state_dir());
                            call.reject("Cloudflare 登录参数无效".to_string());
                            return;
                        }
                    };
                let login = take_json(unsafe {
                    easynet_oauth_present(auth_c.as_ptr(), redirect_c.as_ptr())
                });
                if login.get("ok").and_then(Value::as_bool) != Some(true) {
                    cancel_pending_oauth(&state.state_dir());
                    call.reject(
                        login
                            .get("error")
                            .and_then(Value::as_str)
                            .unwrap_or("Cloudflare 登录失败")
                            .to_string(),
                    );
                    return;
                }
                let callback_url = login
                    .get("callback_url")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_string();
                if callback_url.is_empty() {
                    cancel_pending_oauth(&state.state_dir());
                    call.reject("Cloudflare 登录未返回回调地址".to_string());
                    return;
                }
                let complete_args = json!({"callback_url": callback_url}).to_string();
                let response = easynet_mobile_bridge::call_json(
                    "dns.oauth_complete",
                    &complete_args,
                    &state.state_dir(),
                );
                resolve_bridge_response(&response, call);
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
                        menu_refresh(&state, &result["vpn"].clone());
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
        "server.traffic",
        "server.restart",
        "server.upgrade",
        "server.logs",
        "server.verify",
        "profile.fetch",
        "routing.set",
        "routing.status",
        "routing.enable",
        "routing.set_rules",
        "routing.set_dns",
        "subscription.server_links",
        "profiles.list",
        "profiles.import",
        "profiles.refresh",
        "profiles.select_node",
        "profiles.test_latency",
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
        "cloud.traffic",
        "backup.export",
        "backup.import",
        "profile.hysteria",
        "billing.fetch",
        "backup.list",
        "backup.readiness",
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
            let refresh_menu = matches!(
                method.as_str(),
                "server.add"
                    | "server.remove"
                    | "profile.fetch"
                    | "routing.set"
                    | "routing.set_rules"
                    | "routing.set_dns"
                    | "profiles.list"
                    | "profiles.import"
                    | "profiles.refresh"
                    | "profiles.select_node"
                    | "profiles.test_latency"
                    | "profiles.delete"
                    | "cloud.create"
                    | "cloud.destroy"
                    | "deploy.start"
                    | "deploy.quick"
            );
            let args = if call.data().is_null() {
                "{}".to_string()
            } else {
                call.data().to_string()
            };
            thread::spawn(move || {
                let response = easynet_mobile_bridge::call_json(&method, &args, &state.state_dir());
                let ok = serde_json::from_str::<Value>(&response)
                    .ok()
                    .and_then(|value| value.get("ok").and_then(Value::as_bool))
                    .unwrap_or(false);
                resolve_bridge_response(&response, call);
                if ok && refresh_menu {
                    menu_refresh_current(&state);
                }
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
                let mut batcher = DeployLogBatcher::new(events, id);
                let mut on_event = |chunk: &str| batcher.push(chunk);
                let response = easynet_mobile_bridge::call_json_with_events(
                    &method,
                    &args,
                    &state.state_dir(),
                    &mut on_event,
                );
                batcher.flush();
                resolve_bridge_response(&response, call);
                menu_refresh_current(&state);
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
        host.handle("traffic.status", move |call| {
            thread::spawn(move || {
                call.resolve(ne_traffic());
            });
        });
    }
    {
        host.handle("vpn.device", move |call| {
            thread::spawn(move || {
                let on_demand = ne_on_demand();
                call.resolve(macos_device_payload(&on_demand));
            });
        });
    }
    {
        host.handle("vpn.set_app_split", move |call| {
            call.reject("macOS 不支持按 App 分流；需使用托管配置".to_string());
        });
    }
    {
        host.handle("vpn.set_on_demand", move |call| {
            let enabled = call
                .data()
                .get("enabled")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            thread::spawn(move || {
                let result = ne_set_on_demand(enabled);
                if let Some(error) = result.get("error").and_then(Value::as_str) {
                    call.reject(error.to_string());
                    return;
                }
                call.resolve(macos_device_payload(&result));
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
                remember_last_server(&state, &id);
                let _ = events.send("menu.target", json!({"id": id}));
                let payload = state.connect(&id);
                let _ = events.send("vpn.status", payload.clone());
                menu_refresh(&state, &payload);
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
                menu_refresh(&state, &payload);
                call.resolve(payload);
            });
        });
    }
    {
        let state = Arc::clone(&state);
        host.handle("bridge.event", move |call| {
            eprintln!("[host] bridge.event: {}", call.data());
            if call.data().get("type").and_then(Value::as_str) == Some("menu.selection") {
                let server = call
                    .data()
                    .get("server")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string();
                let changed = if let Ok(mut selected) = MENU_SELECTED_SERVER.lock() {
                    let changed = selected.as_deref() != Some(server.as_str());
                    if changed {
                        *selected = Some(server);
                    }
                    changed
                } else {
                    false
                };
                if changed {
                    let state = Arc::clone(&state);
                    thread::spawn(move || menu_refresh_current(&state));
                }
            }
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
                let mut payload = state.connect(&server);
                eprintln!("[selftest] connect result: {payload}");
                let _ = events.send("vpn.status", payload.clone());
                let mut connected = payload.get("status").and_then(Value::as_str) == Some("connected");
                for _ in 0..60 {
                    if connected || payload.get("status").and_then(Value::as_str) == Some("error") {
                        break;
                    }
                    thread::sleep(Duration::from_millis(200));
                    payload = state.vpn_payload();
                    connected = payload.get("status").and_then(Value::as_str) == Some("connected");
                }
                eprintln!("[selftest] final vpn payload: {payload}");
                let _ = events.send("vpn.status", payload.clone());
                if connected
                    && let Some(target) = http_check
                {
                    let mut last_error = String::new();
                    let mut ok = false;
                    for _ in 0..12 {
                        let result = probe_direct_http(&target);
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

    if !args.background && !args.selftest {
        let events = host.clone();
        let _ = MENU_RUNTIME.set(MenuRuntime {
            state: Arc::clone(&state),
            events,
        });
        unsafe {
            easynet_menu_init(menu_action_callback);
        }
    }

    let poll_events = host.clone();
    let poll_state = Arc::clone(&state);
    options.host = host;
    eprintln!(
        "[host] starting: mode=tun state={} source={} selftest={}",
        state.dirs.root.display(),
        state.source_dir.display(),
        args.selftest
    );
    thread::spawn(move || {
        let mut last_key = String::new();
        loop {
            thread::sleep(Duration::from_millis(400));
            let payload = ne_payload();
            let key = format!(
                "{}|{}|{}",
                payload.get("status").and_then(Value::as_str).unwrap_or(""),
                payload.get("detail").and_then(Value::as_str).unwrap_or(""),
                payload.get("server").and_then(Value::as_str).unwrap_or(""),
            );
            if last_key.is_empty() || key != last_key {
                menu_refresh(&poll_state, &payload);
                if !last_key.is_empty() {
                    let _ = poll_events.send("vpn.status", payload);
                }
            }
            last_key = key;
        }
    });
    run_app(AppSource::Bundle(bundle), options)
}
