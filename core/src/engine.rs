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
    fn profile_paths_and_has() {
        let temp = tempfile::tempdir().unwrap();
        let profile = Profile::new(temp.path());
        assert!(!profile.has(Format::SingBox));
        fs::write(profile.path(Format::SingBox), b"{}").unwrap();
        assert!(profile.has(Format::SingBox));
        assert_eq!(profile.path(Format::UriList), temp.path().join("sub"));
    }
}
