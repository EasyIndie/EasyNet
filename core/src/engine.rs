//! Abstracts the local client core (sing-box today, Xray later).
//!
//! The rest of the app only knows Profiles (a directory of server-generated
//! client configs, one file per format) and this interface. An engine declares
//! which format it consumes and turns it into a runnable local config; UI and
//! core code never build engine-specific JSON themselves (ADR-006).

use std::fmt;
use std::fs;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::Duration;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    SingBox,
    Clash,
    UriList,
}

impl Format {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::SingBox => "singbox",
            Self::Clash => "clash",
            Self::UriList => "sub",
        }
    }
}

impl fmt::Display for Format {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// A directory of fetched client configs for one server.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Profile {
    pub dir: PathBuf,
}

impl Profile {
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        Self { dir: dir.into() }
    }

    pub fn path(&self, format: Format) -> PathBuf {
        self.dir.join(format.as_str())
    }

    pub fn has(&self, format: Format) -> bool {
        fs::metadata(self.path(format))
            .map(|metadata| metadata.is_file())
            .unwrap_or(false)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Mode {
    #[default]
    Proxy,
    Tun,
}

/// Tunes the runnable local config.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Options {
    /// Local mixed (HTTP+SOCKS) proxy port for proxy mode; 0 keeps the
    /// server-generated port.
    pub listen_port: u16,
    /// Proxy mode (loopback mixed inbound) or system TUN mode.
    pub mode: Mode,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            listen_port: 0,
            mode: Mode::Proxy,
        }
    }
}

#[derive(Debug, Clone)]
pub struct CancelToken {
    cancelled: Arc<AtomicBool>,
}

impl CancelToken {
    pub fn new() -> Self {
        Self {
            cancelled: Arc::new(AtomicBool::new(false)),
        }
    }

    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::SeqCst);
    }

    pub fn is_cancelled(&self) -> bool {
        self.cancelled.load(Ordering::SeqCst)
    }
}

impl Default for CancelToken {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EngineError(pub String);

impl EngineError {
    pub fn new(message: impl Into<String>) -> Self {
        Self(message.into())
    }
}

impl fmt::Display for EngineError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for EngineError {}

impl From<io::Error> for EngineError {
    fn from(error: io::Error) -> Self {
        Self(error.to_string())
    }
}

/// A local client core.
pub trait Engine: Send + Sync {
    fn name(&self) -> &'static str;
    /// Profile format this engine consumes.
    fn input(&self) -> Format;
    /// Converts the fetched config into a config safe to run locally.
    fn prepare(&self, src: &[u8], opts: Options) -> Result<Vec<u8>, EngineError>;
    /// Validates a prepared config with the real engine binary.
    fn check(&self, config_path: &Path) -> Result<(), EngineError>;
    /// Runs the engine until it exits or cancel is requested.
    fn run(
        &self,
        config_path: &Path,
        stdout: &mut (dyn Write + Send),
        stderr: &mut (dyn Write + Send),
        cancel: &CancelToken,
    ) -> Result<(), EngineError>;
}

pub const DEFAULT: &str = "sing-box";

pub fn names() -> Vec<&'static str> {
    vec!["sing-box"]
}

pub fn prepare_imported_tun(src: &[u8]) -> Result<Vec<u8>, EngineError> {
    SingBox::prepare_imported(src)
}

pub fn default_engine() -> Box<dyn Engine> {
    Box::new(SingBox)
}

pub fn get(name: &str) -> Result<Box<dyn Engine>, EngineError> {
    match name {
        "sing-box" => Ok(Box::new(SingBox)),
        _ => Err(EngineError::new(format!(
            "unknown engine {name:?} (available: [{}])",
            names().join(" ")
        ))),
    }
}

pub struct SingBox;

impl SingBox {
    fn binary() -> Result<PathBuf, EngineError> {
        if let Some(path) = std::env::var_os("EASYNET_SINGBOX")
            && !path.is_empty()
        {
            return Ok(PathBuf::from(path));
        }
        if let Some(paths) = std::env::var_os("PATH") {
            for dir in std::env::split_paths(&paths) {
                let candidate = dir.join("sing-box");
                if let Ok(metadata) = fs::metadata(&candidate)
                    && metadata.is_file()
                {
                    use std::os::unix::fs::PermissionsExt;
                    if metadata.permissions().mode() & 0o111 != 0 {
                        return Ok(candidate);
                    }
                }
            }
        }
        Err(EngineError::new(
            "sing-box not found on PATH (install it, e.g. `brew install sing-box`, or set EASYNET_SINGBOX)",
        ))
    }

    fn prepare_proxy(src: &[u8], opts: Options) -> Result<Vec<u8>, EngineError> {
        let mut config: serde_json::Value = serde_json::from_slice(src)
            .map_err(|error| EngineError::new(format!("invalid sing-box config: {error}")))?;
        let object = config.as_object_mut().ok_or_else(|| {
            EngineError::new("invalid sing-box config: top-level value must be an object")
        })?;
        let mut proxies = 0usize;
        if let Some(inbounds) = object.get_mut("inbounds").and_then(|v| v.as_array_mut()) {
            for inbound in inbounds {
                let Some(inbound) = inbound.as_object_mut() else {
                    continue;
                };
                let kind = inbound.get("type").and_then(|v| v.as_str());
                if matches!(kind, Some("mixed" | "socks" | "http")) {
                    inbound.insert(
                        "listen".into(),
                        serde_json::Value::String("127.0.0.1".into()),
                    );
                    if opts.listen_port > 0 {
                        inbound.insert(
                            "listen_port".into(),
                            serde_json::Value::from(opts.listen_port),
                        );
                    }
                    proxies += 1;
                }
            }
        }
        if proxies == 0 {
            return Err(EngineError::new(
                "sing-box config has no mixed/socks/http inbound",
            ));
        }
        serde_json::to_vec_pretty(&config).map_err(|error| EngineError::new(error.to_string()))
    }

    fn prepare_tun(src: &[u8]) -> Result<Vec<u8>, EngineError> {
        let mut config: serde_json::Value = serde_json::from_slice(src)
            .map_err(|error| EngineError::new(format!("invalid sing-box config: {error}")))?;
        let object = config.as_object_mut().ok_or_else(|| {
            EngineError::new("invalid sing-box config: top-level value must be an object")
        })?;
        let mut old_tags = Vec::new();
        if let Some(inbounds) = object.get("inbounds").and_then(|v| v.as_array()) {
            for inbound in inbounds {
                let Some(inbound) = inbound.as_object() else {
                    continue;
                };
                let kind = inbound.get("type").and_then(|v| v.as_str());
                if matches!(kind, Some("mixed" | "socks" | "http"))
                    && let Some(tag) = inbound.get("tag").and_then(|v| v.as_str())
                {
                    old_tags.push(tag.to_string());
                }
            }
        }
        if old_tags.is_empty() {
            return Err(EngineError::new(
                "sing-box config has no mixed/socks/http inbound",
            ));
        }
        object.insert(
            "inbounds".into(),
            serde_json::json!([{
                "type": "tun",
                "tag": "tun-in",
                "address": ["172.19.0.1/30"],
                "auto_route": true,
                "strict_route": false,
                "stack": "gvisor",
                "mtu": 1500
            }]),
        );
        // Keep management traffic to the VPN server itself on the physical
        // network; otherwise SSH/API calls from this app enter the TUN and
        // fail with handshake errors while the VPN is connected.
        let mut bypass_domains: Vec<String> = Vec::new();
        let mut bypass_cidrs: Vec<String> = Vec::new();
        let mut direct_tag = "DIRECT".to_string();
        let mut has_direct = false;
        if let Some(outbounds) = object.get("outbounds").and_then(|v| v.as_array()) {
            for outbound in outbounds {
                let kind = outbound.get("type").and_then(|v| v.as_str()).unwrap_or("");
                if kind == "direct" {
                    has_direct = true;
                    if let Some(tag) = outbound.get("tag").and_then(|v| v.as_str()) {
                        direct_tag = tag.to_string();
                    }
                    continue;
                }
                let Some(server) = outbound.get("server").and_then(|v| v.as_str()) else {
                    continue;
                };
                let server = server.trim();
                if server.is_empty() {
                    continue;
                }
                if let Ok(ip) = server.parse::<std::net::IpAddr>() {
                    let cidr = match ip {
                        std::net::IpAddr::V4(v4) => format!("{v4}/32"),
                        std::net::IpAddr::V6(v6) => format!("{v6}/128"),
                    };
                    if !bypass_cidrs.contains(&cidr) {
                        bypass_cidrs.push(cidr);
                    }
                } else if server.contains('.')
                    && server
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-')
                    && !bypass_domains.iter().any(|item| item == server)
                {
                    bypass_domains.push(server.to_string());
                }
            }
        }
        if !has_direct {
            if let Some(outbounds) = object.get_mut("outbounds").and_then(|v| v.as_array_mut()) {
                outbounds.push(serde_json::json!({"type": "direct", "tag": direct_tag}));
            }
        }
        let bypass_rule = if !bypass_domains.is_empty() || !bypass_cidrs.is_empty() {
            let mut rule = serde_json::Map::new();
            rule.insert("inbound".into(), serde_json::Value::String("tun-in".into()));
            if !bypass_domains.is_empty() {
                rule.insert("domain".into(), serde_json::json!(bypass_domains));
            }
            if !bypass_cidrs.is_empty() {
                rule.insert("ip_cidr".into(), serde_json::json!(bypass_cidrs));
            }
            rule.insert(
                "outbound".into(),
                serde_json::Value::String(direct_tag.clone()),
            );
            Some(serde_json::Value::Object(rule))
        } else {
            None
        };
        if let Some(route) = object.get_mut("route").and_then(|v| v.as_object_mut()) {
            if let Some(rules) = route.get_mut("rules").and_then(|v| v.as_array_mut()) {
                for rule in rules.iter_mut() {
                    let Some(rule) = rule.as_object_mut() else {
                        continue;
                    };
                    match rule.get_mut("inbound") {
                        Some(serde_json::Value::String(value))
                            if old_tags.iter().any(|tag| tag == value) =>
                        {
                            *value = "tun-in".into();
                        }
                        Some(serde_json::Value::Array(values)) => {
                            for value in values.iter_mut() {
                                if let serde_json::Value::String(text) = value
                                    && old_tags.iter().any(|tag| tag == text)
                                {
                                    *text = "tun-in".into();
                                }
                            }
                        }
                        _ => {}
                    }
                }
                if let Some(rule) = bypass_rule {
                    rules.insert(0, rule);
                }
            } else if let Some(rule) = bypass_rule {
                route.insert("rules".into(), serde_json::json!([rule]));
            }
            route.insert(
                "auto_detect_interface".into(),
                serde_json::Value::Bool(true),
            );
            route.insert(
                "default_domain_resolver".into(),
                serde_json::Value::String("local".into()),
            );
        } else {
            let rules = bypass_rule
                .map(|rule| serde_json::json!([rule]))
                .unwrap_or_else(|| serde_json::json!([]));
            object.insert(
                "route".into(),
                serde_json::json!({
                    "auto_detect_interface": true,
                    "default_domain_resolver": "local",
                    "final": "Proxy",
                    "rules": rules
                }),
            );
        }
        object.insert(
            "dns".into(),
            serde_json::json!({
                "servers": [
                    {"type": "https", "tag": "remote", "server": "1.1.1.1", "detour": "Proxy"},
                    {"type": "local", "tag": "local"}
                ],
                "final": "remote"
            }),
        );
        serde_json::to_vec_pretty(&config).map_err(|error| EngineError::new(error.to_string()))
    }

    /// Prepares a third-party sing-box profile for system TUN while preserving
    /// the imported inbounds, route, dns and experimental semantics. Only the
    /// platform-required TUN inbound, node bypass rule and routing defaults are
    /// added when missing.
    pub fn prepare_imported(src: &[u8]) -> Result<Vec<u8>, EngineError> {
        let mut config: serde_json::Value = serde_json::from_slice(src)
            .map_err(|error| EngineError::new(format!("invalid sing-box config: {error}")))?;
        let object = config.as_object_mut().ok_or_else(|| {
            EngineError::new("invalid sing-box config: top-level value must be an object")
        })?;

        let mut inbounds = object
            .get("inbounds")
            .and_then(|value| value.as_array())
            .cloned()
            .unwrap_or_default();
        let mut tun_tags: Vec<String> = inbounds
            .iter()
            .filter(|inbound| inbound.get("type").and_then(|value| value.as_str()) == Some("tun"))
            .filter_map(|inbound| inbound.get("tag").and_then(|value| value.as_str()))
            .map(str::to_string)
            .collect();
        if tun_tags.is_empty() {
            let tag = "easynet-tun-in".to_string();
            inbounds.push(serde_json::json!({
                "type": "tun",
                "tag": tag,
                "address": ["172.19.0.1/30"],
                "auto_route": true,
                "strict_route": false,
                "stack": "gvisor",
                "mtu": 1500
            }));
            tun_tags.push(tag);
        }
        let proxy_tags: Vec<String> = inbounds
            .iter()
            .filter(|inbound| {
                matches!(
                    inbound.get("type").and_then(|value| value.as_str()),
                    Some("mixed" | "socks" | "http")
                )
            })
            .filter_map(|inbound| inbound.get("tag").and_then(|value| value.as_str()))
            .map(str::to_string)
            .collect();
        // Imported local proxy inbounds remain usable but bind to loopback only;
        // never expose an imported proxy listener to the LAN from a phone.
        for inbound in inbounds.iter_mut() {
            if let Some(inbound) = inbound.as_object_mut()
                && inbound.get("type").and_then(|value| value.as_str()) != Some("tun")
                && inbound.contains_key("listen")
            {
                inbound.insert(
                    "listen".into(),
                    serde_json::Value::String("127.0.0.1".into()),
                );
            }
        }
        object.insert("inbounds".into(), serde_json::Value::Array(inbounds));

        // Find or add a direct outbound for the node-endpoint bypass rule.
        let mut direct_tag = "DIRECT".to_string();
        let mut has_direct = false;
        let mut bypass_domains: Vec<String> = Vec::new();
        let mut bypass_cidrs: Vec<String> = Vec::new();
        if let Some(outbounds) = object.get("outbounds").and_then(|value| value.as_array()) {
            for outbound in outbounds {
                let kind = outbound
                    .get("type")
                    .and_then(|value| value.as_str())
                    .unwrap_or("");
                if kind == "direct" {
                    has_direct = true;
                    if let Some(tag) = outbound.get("tag").and_then(|value| value.as_str()) {
                        direct_tag = tag.to_string();
                    }
                    continue;
                }
                collect_bypass_server(outbound, &mut bypass_domains, &mut bypass_cidrs);
            }
        }
        if let Some(endpoints) = object.get("endpoints").and_then(|value| value.as_array()) {
            for endpoint in endpoints {
                collect_bypass_server(endpoint, &mut bypass_domains, &mut bypass_cidrs);
            }
        }
        if !has_direct {
            if let Some(outbounds) = object
                .get_mut("outbounds")
                .and_then(|value| value.as_array_mut())
            {
                outbounds.push(serde_json::json!({"type": "direct", "tag": direct_tag}));
            } else {
                object.insert(
                    "outbounds".into(),
                    serde_json::json!([{"type": "direct", "tag": direct_tag}]),
                );
            }
        }

        let final_tag_before_route = object
            .get("route")
            .and_then(|route| route.get("final"))
            .and_then(|value| value.as_str())
            .map(str::to_string);
        if object.get("dns").is_none_or(|value| value.is_null()) {
            let mut remote = serde_json::json!({
                "type": "https",
                "tag": "remote",
                "server": "1.1.1.1"
            });
            if let Some(final_tag) = &final_tag_before_route
                && !final_tag.is_empty()
            {
                remote["detour"] = serde_json::Value::String(final_tag.clone());
            }
            object.insert(
                "dns".into(),
                serde_json::json!({
                    "servers": [
                        remote,
                        {"type": "local", "tag": "local"}
                    ],
                    "final": "remote"
                }),
            );
        }
        let default_resolver = object
            .get("dns")
            .and_then(|dns| dns.get("servers"))
            .and_then(|servers| servers.as_array())
            .and_then(|servers| {
                servers
                    .iter()
                    .find(|server| server.get("tag").and_then(|tag| tag.as_str()) == Some("local"))
                    .or_else(|| servers.first())
                    .and_then(|server| server.get("tag"))
                    .and_then(|tag| tag.as_str())
            })
            .unwrap_or("local")
            .to_string();

        let bypass_rule = if !bypass_domains.is_empty() || !bypass_cidrs.is_empty() {
            let mut rule = serde_json::Map::new();
            rule.insert(
                "inbound".into(),
                if tun_tags.len() == 1 {
                    serde_json::Value::String(tun_tags[0].clone())
                } else {
                    serde_json::json!(tun_tags)
                },
            );
            if !bypass_domains.is_empty() {
                rule.insert("domain".into(), serde_json::json!(bypass_domains));
            }
            if !bypass_cidrs.is_empty() {
                rule.insert("ip_cidr".into(), serde_json::json!(bypass_cidrs));
            }
            rule.insert(
                "outbound".into(),
                serde_json::Value::String(direct_tag.clone()),
            );
            Some(serde_json::Value::Object(rule))
        } else {
            None
        };

        if let Some(route) = object
            .get_mut("route")
            .and_then(|value| value.as_object_mut())
        {
            if let Some(rules) = route
                .get_mut("rules")
                .and_then(|value| value.as_array_mut())
            {
                for rule in rules.iter_mut() {
                    let Some(rule) = rule.as_object_mut() else {
                        continue;
                    };
                    match rule.get_mut("inbound") {
                        Some(serde_json::Value::String(value))
                            if proxy_tags.iter().any(|tag| tag == value) =>
                        {
                            let mut values = serde_json::json!([value.clone()]);
                            for tun in &tun_tags {
                                values.as_array_mut().unwrap().push(serde_json::json!(tun));
                            }
                            *rule.get_mut("inbound").unwrap() = values;
                        }
                        Some(serde_json::Value::Array(values)) => {
                            for tun in &tun_tags {
                                if !values.iter().any(|value| value.as_str() == Some(tun)) {
                                    values.push(serde_json::json!(tun));
                                }
                            }
                        }
                        _ => {}
                    }
                }
                if let Some(rule) = bypass_rule {
                    rules.insert(0, rule);
                }
            } else if let Some(rule) = bypass_rule {
                route.insert("rules".into(), serde_json::json!([rule]));
            }
            route
                .entry("auto_detect_interface".to_string())
                .or_insert(serde_json::Value::Bool(true));
            route
                .entry("default_domain_resolver".to_string())
                .or_insert(serde_json::Value::String(default_resolver));
        } else {
            let mut route = serde_json::Map::new();
            route.insert(
                "auto_detect_interface".into(),
                serde_json::Value::Bool(true),
            );
            route.insert(
                "default_domain_resolver".into(),
                serde_json::Value::String(default_resolver),
            );
            let rules = bypass_rule
                .map(|rule| serde_json::json!([rule]))
                .unwrap_or_else(|| serde_json::json!([]));
            route.insert("rules".into(), rules);
            object.insert("route".into(), serde_json::Value::Object(route));
        }

        serde_json::to_vec_pretty(&config).map_err(|error| EngineError::new(error.to_string()))
    }
}

fn collect_bypass_server(
    outbound: &serde_json::Value,
    domains: &mut Vec<String>,
    cidrs: &mut Vec<String>,
) {
    let Some(server) = outbound.get("server").and_then(|value| value.as_str()) else {
        return;
    };
    let server = server.trim();
    if server.is_empty() {
        return;
    }
    if let Ok(ip) = server.parse::<std::net::IpAddr>() {
        let cidr = match ip {
            std::net::IpAddr::V4(v4) => format!("{v4}/32"),
            std::net::IpAddr::V6(v6) => format!("{v6}/128"),
        };
        if !cidrs.contains(&cidr) {
            cidrs.push(cidr);
        }
    } else if server.contains('.')
        && server
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'.' || byte == b'-')
        && !domains.iter().any(|item| item == server)
    {
        domains.push(server.to_string());
    }
}

impl Engine for SingBox {
    fn name(&self) -> &'static str {
        "sing-box"
    }

    fn input(&self) -> Format {
        Format::SingBox
    }

    fn prepare(&self, src: &[u8], opts: Options) -> Result<Vec<u8>, EngineError> {
        match opts.mode {
            Mode::Proxy => Self::prepare_proxy(src, opts),
            Mode::Tun => Self::prepare_tun(src),
        }
    }

    fn check(&self, config_path: &Path) -> Result<(), EngineError> {
        let binary = Self::binary()?;
        let output = Command::new(&binary)
            .arg("check")
            .arg("-c")
            .arg(config_path)
            .output()
            .map_err(|error| EngineError::new(format!("cannot run sing-box: {error}")))?;
        if output.status.success() {
            return Ok(());
        }
        let mut message = String::new();
        message.push_str(&String::from_utf8_lossy(&output.stderr));
        message.push(' ');
        message.push_str(&String::from_utf8_lossy(&output.stdout));
        Err(EngineError::new(format!(
            "sing-box check failed: {}",
            message.trim()
        )))
    }

    fn run(
        &self,
        config_path: &Path,
        stdout: &mut (dyn Write + Send),
        stderr: &mut (dyn Write + Send),
        cancel: &CancelToken,
    ) -> Result<(), EngineError> {
        let binary = Self::binary()?;
        let mut child = Command::new(&binary)
            .arg("run")
            .arg("-c")
            .arg(config_path)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|error| EngineError::new(format!("cannot run sing-box: {error}")))?;
        let mut child_stdout = child
            .stdout
            .take()
            .ok_or_else(|| EngineError::new("no stdout"))?;
        let mut child_stderr = child
            .stderr
            .take()
            .ok_or_else(|| EngineError::new("no stderr"))?;
        let mut cancelled = false;
        let status = loop {
            match child.try_wait() {
                Ok(Some(status)) => break Some(status),
                Ok(None) => {
                    if cancel.is_cancelled() {
                        let _ = child.kill();
                        let _ = child.wait();
                        cancelled = true;
                        break None;
                    }
                    thread::sleep(Duration::from_millis(50));
                }
                Err(error) => {
                    let _ = child.kill();
                    return Err(EngineError::new(format!("wait sing-box: {error}")));
                }
            }
        };
        let copy_result: Result<(), io::Error> = thread::scope(|scope| {
            let out_handle = scope.spawn(move || -> io::Result<()> {
                let mut buffer = [0u8; 8192];
                loop {
                    let n = child_stdout.read(&mut buffer)?;
                    if n == 0 {
                        return Ok(());
                    }
                    stdout.write_all(&buffer[..n])?;
                    stdout.flush()?;
                }
            });
            let err_handle = scope.spawn(move || -> io::Result<()> {
                let mut buffer = [0u8; 8192];
                loop {
                    let n = child_stderr.read(&mut buffer)?;
                    if n == 0 {
                        return Ok(());
                    }
                    stderr.write_all(&buffer[..n])?;
                    stderr.flush()?;
                }
            });
            out_handle
                .join()
                .map_err(|_| io::Error::other("stdout thread panicked"))??;
            err_handle
                .join()
                .map_err(|_| io::Error::other("stderr thread panicked"))??;
            Ok(())
        });
        copy_result?;
        if cancelled {
            return Ok(());
        }
        match status {
            Some(status) if status.success() => Ok(()),
            Some(status) => Err(EngineError::new(format!("sing-box exited ({status})"))),
            None => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    const SERVER_CONFIG: &str = r#"{
  "log": {"level": "info", "timestamp": true},
  "inbounds": [{"type": "mixed", "tag": "mixed-in", "listen": "0.0.0.0", "listen_port": 7890}],
  "outbounds": [{"type": "selector", "tag": "Proxy", "outbounds": ["DIRECT"]}, {"type": "direct", "tag": "DIRECT"}],
  "route": {"final": "Proxy", "rule_set": [{"tag": "big", "update_interval": 86400000000000}]}
}"#;

    #[test]
    fn prepare_binds_loopback_and_keeps_numbers() {
        let engine = get("sing-box").unwrap();
        assert_eq!(engine.input(), Format::SingBox);
        let out = engine
            .prepare(
                SERVER_CONFIG.as_bytes(),
                Options {
                    listen_port: 10808,
                    mode: Mode::Proxy,
                },
            )
            .unwrap();
        let config: serde_json::Value = serde_json::from_slice(&out).unwrap();
        let inbound = &config["inbounds"][0];
        assert_eq!(inbound["listen"], "127.0.0.1");
        assert_eq!(inbound["listen_port"], 10808);
        assert_eq!(config["route"]["final"], "Proxy");
        assert!(String::from_utf8(out).unwrap().contains("86400000000000"));
    }

    #[test]
    fn prepare_rejects_and_unknown_engine() {
        let engine = get("sing-box").unwrap();
        assert!(
            engine
                .prepare(b"{\"inbounds\":[{\"type\":\"tun\"}]}", Options::default())
                .is_err()
        );
        assert!(engine.prepare(b"not json", Options::default()).is_err());
        assert!(get("xray").is_err());
    }

    #[test]
    fn prepare_tun_rewrites_inbounds_and_rules() {
        let engine = get("sing-box").unwrap();
        let out = engine
            .prepare(
                SERVER_CONFIG.as_bytes(),
                Options {
                    mode: Mode::Tun,
                    ..Default::default()
                },
            )
            .unwrap();
        let config: serde_json::Value = serde_json::from_slice(&out).unwrap();
        assert_eq!(config["inbounds"][0]["type"], "tun");
        assert_eq!(config["inbounds"][0]["tag"], "tun-in");
        assert_eq!(config["inbounds"][0]["auto_route"], true);
        assert_eq!(config["inbounds"][0]["stack"], "gvisor");
        assert_eq!(config["route"]["auto_detect_interface"], true);
        assert_eq!(config["route"]["default_domain_resolver"], "local");
        assert_eq!(config["dns"]["final"], "remote");
    }

    #[test]
    fn prepare_tun_bypasses_server_traffic_to_direct() {
        let engine = get("sing-box").unwrap();
        let out = engine
            .prepare(
                REALISTIC_CONFIG.as_bytes(),
                Options {
                    listen_port: 17890,
                    mode: Mode::Tun,
                },
            )
            .unwrap();
        let config: serde_json::Value = serde_json::from_slice(&out).unwrap();
        let rule = &config["route"]["rules"][0];
        assert_eq!(rule["inbound"], "tun-in");
        assert_eq!(rule["outbound"], "DIRECT");
        assert_eq!(rule["domain"], serde_json::json!(["edge.example.com"]));
        assert_eq!(rule["ip_cidr"], serde_json::json!(["203.0.113.7/32"]));
    }

    const REALISTIC_CONFIG: &str = r#"{
  "log": {"level": "info"},
  "inbounds": [{"type": "mixed", "tag": "mixed-in", "listen": "0.0.0.0", "listen_port": 7890}],
  "outbounds": [
    {"type": "selector", "tag": "Proxy", "outbounds": ["hy2", "reality", "DIRECT"]},
    {"type": "hysteria2", "tag": "hy2", "server": "edge.example.com", "server_port": 443, "password": "x",
     "tls": {"enabled": true, "server_name": "edge.example.com"}},
    {"type": "vless", "tag": "reality", "server": "203.0.113.7", "server_port": 8443,
     "uuid": "b831381d-6324-4d53-ad4f-8cda48b30811", "flow": "xtls-rprx-vision",
     "tls": {"enabled": true, "server_name": "edge.example.com", "utls": {"enabled": true, "fingerprint": "chrome"},
             "reality": {"enabled": true, "public_key": "jNXHt1yRo0vDuchQlIP6Z0ZvjT3KtzVI-T4E7RoLJS0", "short_id": "0123abcd"}}},
    {"type": "direct", "tag": "DIRECT"}
  ],
  "route": {"final": "Proxy"}
}"#;

    #[test]
    fn check_real_binary() {
        let Ok(_) = SingBox::binary() else {
            return;
        };
        let engine = get("sing-box").unwrap();
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("run.json");
        for mode in [Mode::Proxy, Mode::Tun] {
            let out = engine
                .prepare(
                    REALISTIC_CONFIG.as_bytes(),
                    Options {
                        listen_port: 17890,
                        mode,
                    },
                )
                .unwrap();
            fs::write(&path, out).unwrap();
            fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
            engine.check(&path).unwrap();
        }
        fs::write(&path, b"{\"outbounds\":[{\"type\":\"nope\"}]}").unwrap();
        assert!(engine.check(&path).is_err());
    }

    #[test]
    fn prepare_imported_preserves_dns_route_and_experimental() {
        let source = r#"{
  "log": {"level": "info"},
  "experimental": {"cache_file": {"enabled": true}},
  "dns": {
    "servers": [{"type": "udp", "tag": "dns-local", "server": "203.0.113.53"}],
    "final": "dns-local"
  },
  "inbounds": [{"type": "mixed", "tag": "mixed-in", "listen": "127.0.0.1", "listen_port": 7890}],
  "outbounds": [
    {"type": "selector", "tag": "Proxy", "outbounds": ["node"]},
    {"type": "hysteria2", "tag": "node", "server": "edge.example.com", "server_port": 443, "password": "x",
     "tls": {"enabled": true, "server_name": "edge.example.com"}}
  ],
  "route": {
    "rules": [{"inbound": "mixed-in", "action": "sniff"}, {"domain": ["example.com"], "outbound": "node"}],
    "final": "Proxy"
  }
}"#;
        let prepared = prepare_imported_tun(source.as_bytes()).unwrap();
        let config: serde_json::Value = serde_json::from_slice(&prepared).unwrap();
        assert_eq!(config["experimental"]["cache_file"]["enabled"], true);
        assert_eq!(config["dns"]["final"], "dns-local");
        assert_eq!(config["dns"]["servers"][0]["server"], "203.0.113.53");
        let inbounds = config["inbounds"].as_array().unwrap();
        assert_eq!(inbounds.len(), 2);
        assert_eq!(inbounds[0]["tag"], "mixed-in");
        assert_eq!(inbounds[0]["listen"], "127.0.0.1");
        assert_eq!(inbounds[1]["type"], "tun");
        assert_eq!(config["route"]["rules"][0]["outbound"], "DIRECT");
        assert_eq!(
            config["route"]["rules"][1]["inbound"],
            serde_json::json!(["mixed-in", "easynet-tun-in"])
        );
        assert_eq!(config["route"]["rules"][2]["outbound"], "node");
        assert_eq!(config["route"]["final"], "Proxy");
        if let Ok(engine) = get("sing-box") {
            let temp = tempfile::tempdir().unwrap();
            let path = temp.path().join("imported.json");
            fs::write(&path, prepared).unwrap();
            engine.check(&path).unwrap();
        }
    }

    #[test]
    fn profile_paths_and_has() {
        let temp = tempfile::tempdir().unwrap();
        let profile = Profile::new(temp.path());
        assert!(!profile.has(Format::SingBox));
        fs::write(profile.path(Format::SingBox), b"{}").unwrap();
        assert!(profile.has(Format::SingBox));
        assert_eq!(profile.path(Format::UriList), temp.path().join("sub"));
    }
}
