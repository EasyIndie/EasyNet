//! Abstracts the local client core (sing-box today, Xray later).
//!
//! The rest of the app only knows Profiles (a directory of server-generated
//! client configs, one file per format) and this interface. An engine declares
//! which format it consumes and turns it into a runnable local config; UI and
//! core code never build engine-specific JSON themselves (ADR-006).

use std::collections::HashSet;
use std::fmt;
use std::fs;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use url::Url;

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

/// Per-device split-routing policy applied to self-hosted `/singbox`
/// profiles. Imported third-party profiles keep their original route
/// semantics and are not affected by this preference.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RoutingMode {
    /// Keep server-published split rules (CN direct, ads reject, private
    /// direct) and route everything else through the proxy.
    #[default]
    Smart,
    /// Send all traffic through the selected proxy; ignore split rule sets.
    Global,
    /// Bypass the proxy entirely.
    Direct,
}

impl RoutingMode {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Smart => "smart",
            Self::Global => "global",
            Self::Direct => "direct",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "smart" => Some(Self::Smart),
            "global" => Some(Self::Global),
            "direct" => Some(Self::Direct),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RoutingRuleKind {
    Domain,
    DomainSuffix,
    IpCidr,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RoutingAction {
    Direct,
    Proxy,
    Reject,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CustomRule {
    pub kind: RoutingRuleKind,
    pub value: String,
    pub action: RoutingAction,
}

fn normalize_domain(value: &str, suffix: bool) -> Result<String, String> {
    let mut domain = value.trim().to_ascii_lowercase();
    if suffix {
        domain = domain.trim_start_matches('.').to_string();
    }
    domain = domain.trim_end_matches('.').to_string();
    if domain.is_empty() || domain.len() > 253 {
        return Err("域名长度必须为 1-253 个字符".into());
    }
    if !domain
        .bytes()
        .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'.')
    {
        return Err("域名只能包含字母、数字、连字符和点".into());
    }
    for label in domain.split('.') {
        if label.is_empty() || label.len() > 63 {
            return Err("域名标签长度无效".into());
        }
        if label.starts_with('-') || label.ends_with('-') {
            return Err("域名标签不能以连字符开头或结尾".into());
        }
    }
    Ok(domain)
}

fn normalize_cidr(value: &str) -> Result<String, String> {
    let raw = value.trim();
    if raw.is_empty() || raw.len() > 64 {
        return Err("CIDR 格式无效".into());
    }
    let (ip_text, prefix_text) = match raw.split_once('/') {
        Some((ip, prefix)) => (ip, Some(prefix)),
        None => (raw, None),
    };
    let ip: std::net::IpAddr = ip_text.parse().map_err(|_| "IP 地址格式无效".to_string())?;
    let max_prefix = if ip.is_ipv4() { 32u8 } else { 128u8 };
    let prefix = match prefix_text {
        Some(text) => text
            .parse::<u8>()
            .map_err(|_| "CIDR 前缀长度无效".to_string())?,
        None => max_prefix,
    };
    if prefix > max_prefix {
        return Err(format!("CIDR 前缀不能超过 /{max_prefix}"));
    }
    Ok(format!("{ip}/{prefix}"))
}

impl CustomRule {
    pub fn parse(kind: &str, value: &str, action: &str) -> Result<Self, String> {
        let kind = match kind.trim().to_ascii_lowercase().as_str() {
            "domain" => RoutingRuleKind::Domain,
            "domain_suffix" => RoutingRuleKind::DomainSuffix,
            "ip_cidr" => RoutingRuleKind::IpCidr,
            _ => return Err("规则类型必须是 domain、domain_suffix 或 ip_cidr".into()),
        };
        let action = match action.trim().to_ascii_lowercase().as_str() {
            "direct" => RoutingAction::Direct,
            "proxy" => RoutingAction::Proxy,
            "reject" => RoutingAction::Reject,
            _ => return Err("规则动作必须是 direct、proxy 或 reject".into()),
        };
        let value = match kind {
            RoutingRuleKind::Domain => normalize_domain(value, false)?,
            RoutingRuleKind::DomainSuffix => normalize_domain(value, true)?,
            RoutingRuleKind::IpCidr => normalize_cidr(value)?,
        };
        Ok(Self {
            kind,
            value,
            action,
        })
    }

    fn to_json_rule(&self, direct_tag: &str, proxy_tag: &str, reject_tag: &str) -> Value {
        let tag = match self.action {
            RoutingAction::Direct => direct_tag,
            RoutingAction::Proxy => proxy_tag,
            RoutingAction::Reject => reject_tag,
        };
        let mut rule = serde_json::Map::new();
        let key = match self.kind {
            RoutingRuleKind::Domain => "domain",
            RoutingRuleKind::DomainSuffix => "domain_suffix",
            RoutingRuleKind::IpCidr => "ip_cidr",
        };
        rule.insert(key.into(), serde_json::json!([self.value]));
        rule.insert("outbound".into(), Value::String(tag.to_string()));
        Value::Object(rule)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DnsMode {
    #[default]
    Auto,
    Remote,
    Local,
    FakeIp,
}

impl DnsMode {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Remote => "remote",
            Self::Local => "local",
            Self::FakeIp => "fakeip",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "auto" => Some(Self::Auto),
            "remote" => Some(Self::Remote),
            "local" => Some(Self::Local),
            "fakeip" => Some(Self::FakeIp),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DnsConfig {
    pub mode: DnsMode,
    pub remote_url: String,
}

pub const DEFAULT_DOH_URL: &str = "https://1.1.1.1/dns-query";

impl Default for DnsConfig {
    fn default() -> Self {
        Self {
            mode: DnsMode::Auto,
            remote_url: DEFAULT_DOH_URL.into(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct DohEndpoint {
    server: String,
    port: u16,
    path: String,
}

fn parse_doh_url(value: &str) -> Result<DohEndpoint, String> {
    let raw = value.trim();
    if raw.is_empty() || raw.len() > 512 {
        return Err("DoH 地址长度无效".into());
    }
    let parsed = Url::parse(raw).map_err(|_| "DoH 地址格式无效".to_string())?;
    if parsed.scheme() != "https" {
        return Err("DoH 地址必须使用 HTTPS".into());
    }
    if !parsed.username().is_empty() || parsed.password().is_some() {
        return Err("DoH 地址不能包含登录凭据".into());
    }
    if parsed.query().is_some() || parsed.fragment().is_some() {
        return Err("DoH 地址不能包含查询参数或片段".into());
    }
    let host = parsed
        .host_str()
        .map(str::trim)
        .filter(|host| !host.is_empty())
        .ok_or_else(|| "DoH 地址缺少主机名".to_string())?;
    let path = match parsed.path() {
        "" | "/" => "/dns-query".to_string(),
        path => path.to_string(),
    };
    if path.contains(char::is_whitespace) || path.contains("..") {
        return Err("DoH 路径无效".into());
    }
    Ok(DohEndpoint {
        server: host.trim_matches(['[', ']']).to_string(),
        port: parsed.port().unwrap_or(443),
        path,
    })
}

impl DnsConfig {
    pub fn parse(mode: &str, remote_url: &str) -> Result<Self, String> {
        let mode = DnsMode::parse(mode).ok_or_else(|| "DNS 模式无效".to_string())?;
        let remote_url = if remote_url.trim().is_empty() {
            DEFAULT_DOH_URL.to_string()
        } else {
            remote_url.trim().to_string()
        };
        parse_doh_url(&remote_url)?;
        Ok(Self { mode, remote_url })
    }

    fn remote_server(&self, proxy_tag: &str) -> Result<Value, String> {
        let endpoint = parse_doh_url(&self.remote_url)?;
        let mut server = serde_json::Map::new();
        server.insert("type".into(), Value::String("https".into()));
        server.insert("tag".into(), Value::String("remote".into()));
        server.insert("server".into(), Value::String(endpoint.server.clone()));
        server.insert("server_port".into(), serde_json::json!(endpoint.port));
        server.insert("path".into(), Value::String(endpoint.path));
        server.insert("detour".into(), Value::String(proxy_tag.to_string()));
        if endpoint.server.parse::<std::net::IpAddr>().is_err() {
            server.insert("domain_resolver".into(), Value::String("local".into()));
        }
        Ok(Value::Object(server))
    }
}

/// Tunes the runnable local config.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Options {
    /// Local mixed (HTTP+SOCKS) proxy port for proxy mode; 0 keeps the
    /// server-generated port.
    pub listen_port: u16,
    /// Proxy mode (loopback mixed inbound) or system TUN mode.
    pub mode: Mode,
    /// Split-routing policy for self-hosted profiles in TUN mode.
    pub routing: RoutingMode,
    /// Per-device custom split rules (self-hosted profiles only).
    pub custom_rules: Vec<CustomRule>,
    /// Per-device DNS mode and custom DoH upstream (self-hosted TUN only).
    pub dns: DnsConfig,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            listen_port: 0,
            mode: Mode::Proxy,
            routing: RoutingMode::Smart,
            custom_rules: Vec::new(),
            dns: DnsConfig::default(),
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

/// Sanitizes untrusted imported sing-box configuration. Only safe top-level
/// sections, loopback local proxy inbounds, safe experimental-free routing and
/// DNS are retained. Returns human-readable warnings for removed parts.
pub fn sanitize_imported_config(
    config: &mut serde_json::Value,
) -> Result<Vec<String>, EngineError> {
    let mut warnings = Vec::new();
    let object = config.as_object_mut().ok_or_else(|| {
        EngineError::new("invalid sing-box config: top-level value must be an object")
    })?;
    let keys: Vec<String> = object.keys().cloned().collect();
    for key in keys {
        if !matches!(
            key.as_str(),
            "log" | "dns" | "inbounds" | "outbounds" | "route"
        ) && object.remove(&key).is_some()
        {
            warnings.push(format!("已移除导入配置中的 {key}（安全策略）"));
        }
    }
    if let Some(log) = object.get_mut("log") {
        if let Some(log_obj) = log.as_object_mut() {
            if log_obj.remove("output").is_some() {
                warnings.push("已移除导入配置的日志输出文件路径".into());
            }
            log_obj.retain(|key, _| matches!(key.as_str(), "level" | "timestamp"));
        } else {
            object.remove("log");
        }
    }
    let mut clean_inbounds = Vec::new();
    let mut used_tags = HashSet::new();
    if let Some(inbounds) = object.remove("inbounds") {
        if let Some(items) = inbounds.as_array() {
            for (index, inbound) in items.iter().enumerate() {
                let Some(inbound) = inbound.as_object() else {
                    warnings.push("已跳过无效的 inbound".into());
                    continue;
                };
                let kind = inbound
                    .get("type")
                    .and_then(serde_json::Value::as_str)
                    .unwrap_or("");
                if kind == "tun" {
                    warnings.push("已移除导入配置中的 TUN inbound（改由平台生成）".into());
                    continue;
                }
                if !matches!(kind, "mixed" | "socks" | "http") {
                    warnings.push(format!("已移除不支持的 inbound 类型：{kind}"));
                    continue;
                }
                let port = inbound
                    .get("listen_port")
                    .and_then(serde_json::Value::as_u64)
                    .unwrap_or(0);
                if !(1..=65535).contains(&port) {
                    warnings.push(format!("已移除端口无效的 {kind} inbound"));
                    continue;
                }
                let raw_tag = inbound
                    .get("tag")
                    .and_then(serde_json::Value::as_str)
                    .map(str::trim)
                    .filter(|tag| !tag.is_empty())
                    .map(str::to_string)
                    .unwrap_or_else(|| format!("easynet-{kind}-{}", index + 1));
                let mut tag = raw_tag.clone();
                if tag == "easynet-tun-in" || used_tags.contains(&tag) {
                    let mut counter = 2;
                    loop {
                        let candidate = format!("{raw_tag}-{counter}");
                        if candidate != "easynet-tun-in" && !used_tags.contains(&candidate) {
                            tag = candidate;
                            break;
                        }
                        counter += 1;
                    }
                    warnings.push(format!("已重命名重复 inbound tag：{raw_tag}"));
                }
                used_tags.insert(tag.clone());
                let mut clean = serde_json::Map::new();
                clean.insert("type".into(), serde_json::Value::String(kind.into()));
                clean.insert("tag".into(), serde_json::Value::String(tag));
                clean.insert(
                    "listen".into(),
                    serde_json::Value::String("127.0.0.1".into()),
                );
                clean.insert("listen_port".into(), serde_json::json!(port));
                // Keep only a small allowlist of non-network-settings fields.
                for key in [
                    "users",
                    "udp",
                    "udp_timeout",
                    "udp_fragment",
                    "sniff",
                    "sniff_override_destination",
                    "domain_strategy",
                    "tcp_fast_open",
                ] {
                    if let Some(value) = inbound.get(key)
                        && !(key == "users" && kind != "mixed" && kind != "socks" && kind != "http")
                    {
                        clean.insert(key.into(), value.clone());
                    }
                }
                clean_inbounds.push(serde_json::Value::Object(clean));
            }
        } else {
            warnings.push("已移除无效的 inbounds".into());
        }
    }
    if clean_inbounds.is_empty() {
        object.remove("inbounds");
    } else {
        object.insert("inbounds".into(), serde_json::Value::Array(clean_inbounds));
    }
    if let Some(route) = object.get_mut("route") {
        if let Some(route_obj) = route.as_object_mut() {
            if route_obj.remove("rule_set").is_some() {
                warnings.push("已移除导入配置的 rule_set（安全策略）".into());
            }
            if route_obj.remove("default_http_client").is_some() {
                warnings.push("已移除导入配置的 default_http_client（安全策略）".into());
            }
            if let Some(rules) = route_obj
                .get_mut("rules")
                .and_then(serde_json::Value::as_array_mut)
            {
                let before = rules.len();
                rules.retain(|rule| {
                    let Some(rule_obj) = rule.as_object() else {
                        return false;
                    };
                    if rule_obj.contains_key("rule_set") {
                        return false;
                    }
                    if let Some(action) = rule_obj.get("action").and_then(serde_json::Value::as_str)
                        && !matches!(
                            action,
                            "route"
                                | "sniff"
                                | "resolve"
                                | "reject"
                                | "hijack-dns"
                                | "route-options"
                        )
                    {
                        return false;
                    }
                    true
                });
                if rules.len() != before {
                    warnings.push(format!(
                        "已移除 {} 条引用 rule_set 或不受支持 action 的路由规则",
                        before - rules.len()
                    ));
                }
            }
        } else {
            object.remove("route");
            warnings.push("已移除无效的 route 配置".into());
        }
    }
    if let Some(dns) = object.get_mut("dns") {
        if let Some(dns_obj) = dns.as_object_mut() {
            if let Some(rules) = dns_obj
                .get_mut("rules")
                .and_then(serde_json::Value::as_array_mut)
            {
                let before = rules.len();
                rules.retain(|rule| {
                    rule.as_object()
                        .map(|obj| !obj.contains_key("rule_set"))
                        .unwrap_or(false)
                });
                if rules.len() != before {
                    warnings.push(format!(
                        "已移除 {} 条引用 rule_set 的 DNS 规则",
                        before - rules.len()
                    ));
                }
            }
            if let Some(servers) = dns_obj
                .get_mut("servers")
                .and_then(serde_json::Value::as_array_mut)
            {
                let before = servers.len();
                servers.retain(|server| {
                    let Some(obj) = server.as_object() else {
                        return false;
                    };
                    let kind = obj
                        .get("type")
                        .and_then(serde_json::Value::as_str)
                        .unwrap_or("");
                    matches!(
                        kind,
                        "udp"
                            | "tcp"
                            | "tls"
                            | "https"
                            | "quic"
                            | "h3"
                            | "local"
                            | "hosts"
                            | "fakeip"
                    )
                });
                if servers.len() != before {
                    warnings.push(format!(
                        "已移除 {} 个不受支持的 DNS 服务器类型",
                        before - servers.len()
                    ));
                }
            }
        } else {
            object.remove("dns");
            warnings.push("已移除无效的 dns 配置".into());
        }
    }
    Ok(warnings)
}

/// Rejects outbound types unsupported by the imported-profile contract and any
/// TLS configuration that disables certificate verification.
pub fn validate_imported_outbounds(config: &serde_json::Value) -> Result<(), EngineError> {
    let Some(outbounds) = config
        .get("outbounds")
        .and_then(serde_json::Value::as_array)
    else {
        return Ok(());
    };
    for outbound in outbounds {
        let kind = outbound
            .get("type")
            .and_then(serde_json::Value::as_str)
            .unwrap_or("");
        if !matches!(
            kind,
            "selector"
                | "urltest"
                | "direct"
                | "block"
                | "dns"
                | "vless"
                | "hysteria2"
                | "shadowsocks"
        ) {
            return Err(EngineError::new(format!("不支持的出站类型：{kind}")));
        }
        if outbound
            .get("tls")
            .and_then(|tls| tls.get("insecure"))
            .is_some_and(|value| value.as_bool() == Some(true) || value.as_str() == Some("true"))
        {
            return Err(EngineError::new(
                "不安全：节点关闭了 TLS 证书校验，拒绝连接",
            ));
        }
    }
    Ok(())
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
    pub fn is_available() -> bool {
        Self::binary().is_ok()
    }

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

    fn prepare_tun(src: &[u8], opts: Options) -> Result<Vec<u8>, EngineError> {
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
        if !has_direct
            && let Some(outbounds) = object.get_mut("outbounds").and_then(|v| v.as_array_mut())
        {
            outbounds.push(serde_json::json!({"type": "direct", "tag": direct_tag}));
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
        let routing = opts.routing;
        let mut proxy_tag = "Proxy".to_string();
        let mut reject_tag = "REJECT".to_string();
        if let Some(outbounds) = object.get("outbounds").and_then(|v| v.as_array()) {
            for outbound in outbounds {
                let kind = outbound.get("type").and_then(|v| v.as_str()).unwrap_or("");
                let tag = outbound.get("tag").and_then(|v| v.as_str()).unwrap_or("");
                if kind == "selector" && tag == "Proxy" {
                    proxy_tag = tag.to_string();
                } else if kind == "block" && !tag.is_empty() {
                    reject_tag = tag.to_string();
                }
            }
        }
        if let Some(final_tag) = object
            .get("route")
            .and_then(|route| route.get("final"))
            .and_then(|value| value.as_str())
            .filter(|tag| !tag.is_empty() && *tag != "DIRECT" && *tag != "REJECT")
        {
            proxy_tag = final_tag.to_string();
        }
        let mut cn_domains_rule_set = false;
        let mut dropped_rule_set = false;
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
            }
            cn_domains_rule_set = route
                .get("rule_set")
                .and_then(serde_json::Value::as_array)
                .map(|sets| {
                    sets.iter().any(|set| {
                        set.get("tag").and_then(serde_json::Value::as_str) == Some("cn-domains")
                    })
                })
                .unwrap_or(false);
            if routing != RoutingMode::Smart {
                if let Some(rules) = route.get_mut("rules").and_then(|v| v.as_array_mut()) {
                    rules.retain(|rule| {
                        rule.get("action")
                            .and_then(serde_json::Value::as_str)
                            .map(|action| matches!(action, "sniff" | "hijack-dns"))
                            .unwrap_or(false)
                    });
                }
                if route.remove("rule_set").is_some() {
                    dropped_rule_set = true;
                }
                route.remove("default_http_client");
                let previous_final = route
                    .get("final")
                    .and_then(serde_json::Value::as_str)
                    .filter(|tag| !tag.is_empty() && *tag != "DIRECT" && *tag != "REJECT")
                    .map(str::to_string)
                    .unwrap_or_else(|| "Proxy".into());
                let final_tag = if routing == RoutingMode::Direct {
                    direct_tag.clone()
                } else {
                    previous_final
                };
                route.insert("final".into(), serde_json::Value::String(final_tag));
            }
            if let Some(rules) = route.get_mut("rules").and_then(|v| v.as_array_mut()) {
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
            let final_tag = if routing == RoutingMode::Direct {
                direct_tag.as_str()
            } else {
                "Proxy"
            };
            object.insert(
                "route".into(),
                serde_json::json!({
                    "auto_detect_interface": true,
                    "default_domain_resolver": "local",
                    "final": final_tag,
                    "rules": rules
                }),
            );
            dropped_rule_set = routing != RoutingMode::Smart;
        }
        if dropped_rule_set {
            object.remove("http_clients");
        }
        let route_object = object
            .entry("route".to_string())
            .or_insert_with(|| serde_json::json!({}));
        if let Some(route_object) = route_object.as_object_mut() {
            ensure_tun_dns_hijack(route_object, "tun-in");
        }
        if !opts.custom_rules.is_empty() {
            let custom: Vec<Value> = opts
                .custom_rules
                .iter()
                .map(|rule| rule.to_json_rule(&direct_tag, &proxy_tag, &reject_tag))
                .collect();
            if let Some(rules) = object
                .get_mut("route")
                .and_then(|route| route.get_mut("rules"))
                .and_then(|rules| rules.as_array_mut())
            {
                let insert_at = rules
                    .iter()
                    .rposition(|rule| rule.get("action").and_then(|v| v.as_str()) == Some("sniff"))
                    .map(|index| index + 1)
                    .unwrap_or(rules.len());
                rules.splice(insert_at..insert_at, custom);
            }
        }
        let remote_dns = opts
            .dns
            .remote_server(&proxy_tag)
            .map_err(EngineError::new)?;
        let local_dns = serde_json::json!({"type": "local", "tag": "local"});
        let dns = if routing == RoutingMode::Direct {
            serde_json::json!({
                "servers": [local_dns],
                "final": "local"
            })
        } else {
            match opts.dns.mode {
                DnsMode::Local => serde_json::json!({
                    "servers": [local_dns],
                    "rules": [],
                    "final": "local"
                }),
                DnsMode::Remote => serde_json::json!({
                    "servers": [remote_dns, local_dns],
                    "rules": [],
                    "final": "remote"
                }),
                DnsMode::FakeIp => {
                    let mut rules = Vec::new();
                    if routing == RoutingMode::Smart && cn_domains_rule_set {
                        rules.push(serde_json::json!({
                            "rule_set": "cn-domains",
                            "action": "route",
                            "server": "local"
                        }));
                    }
                    rules.push(serde_json::json!({
                        "query_type": ["A", "AAAA"],
                        "action": "route",
                        "server": "fakeip"
                    }));
                    serde_json::json!({
                        "servers": [
                            remote_dns,
                            {"type": "fakeip", "tag": "fakeip", "inet4_range": "198.18.0.0/15", "inet6_range": "fc00::/18"},
                            local_dns
                        ],
                        "rules": rules,
                        "final": "remote"
                    })
                }
                DnsMode::Auto => match routing {
                    RoutingMode::Smart => {
                        let mut rules = Vec::new();
                        if cn_domains_rule_set {
                            rules.push(serde_json::json!({
                                "rule_set": "cn-domains",
                                "action": "route",
                                "server": "local"
                            }));
                        }
                        serde_json::json!({
                            "servers": [remote_dns, local_dns],
                            "rules": rules,
                            "final": "remote"
                        })
                    }
                    RoutingMode::Global => serde_json::json!({
                        "servers": [remote_dns, local_dns],
                        "rules": [],
                        "final": "remote"
                    }),
                    RoutingMode::Direct => unreachable!(),
                },
            }
        };
        object.insert("dns".into(), dns);
        serde_json::to_vec_pretty(&config).map_err(|error| EngineError::new(error.to_string()))
    }

    /// Prepares a third-party sing-box profile for system TUN while preserving
    /// safe imported route/dns/local-proxy semantics. Imported TUN inbounds,
    /// experimental blocks, remote rule sets and non-loopback listeners are
    /// stripped/rejected by [`sanitize_imported_config`].
    pub fn prepare_imported(src: &[u8]) -> Result<Vec<u8>, EngineError> {
        let mut config: serde_json::Value = serde_json::from_slice(src)
            .map_err(|error| EngineError::new(format!("invalid sing-box config: {error}")))?;
        sanitize_imported_config(&mut config)?;
        validate_imported_outbounds(&config)?;
        let object = config.as_object_mut().ok_or_else(|| {
            EngineError::new("invalid sing-box config: top-level value must be an object")
        })?;

        let mut inbounds = object
            .get("inbounds")
            .and_then(|value| value.as_array())
            .cloned()
            .unwrap_or_default();
        let mut tun_tags: Vec<String> = Vec::new();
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
        tun_tags.push(tag.clone());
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
        if let Some(route) = object
            .get_mut("route")
            .and_then(|value| value.as_object_mut())
        {
            ensure_tun_dns_hijack(route, tag.as_str());
        }

        serde_json::to_vec_pretty(&config).map_err(|error| EngineError::new(error.to_string()))
    }
}

/// Ensures the platform TUN inbound hijacks DNS packets to port 53 so the
/// engine's own DNS resolver (rather than the proxy outbound) answers queries.
fn ensure_tun_dns_hijack(route: &mut serde_json::Map<String, serde_json::Value>, inbound: &str) {
    let rules = route
        .entry("rules".to_string())
        .or_insert_with(|| serde_json::Value::Array(Vec::new()));
    if !rules.is_array() {
        *rules = serde_json::Value::Array(Vec::new());
    }
    let Some(rules) = rules.as_array_mut() else {
        return;
    };
    let already = rules.iter().any(|rule| {
        if rule.get("action").and_then(serde_json::Value::as_str) != Some("hijack-dns") {
            return false;
        }
        match rule.get("inbound") {
            None => true,
            Some(serde_json::Value::String(tag)) => tag == inbound,
            Some(serde_json::Value::Array(tags)) => {
                tags.iter().any(|tag| tag.as_str() == Some(inbound))
            }
            _ => false,
        }
    });
    if !already {
        rules.insert(
            0,
            serde_json::json!({"inbound": inbound, "port": 53, "action": "hijack-dns"}),
        );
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
            Mode::Tun => Self::prepare_tun(src, opts),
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
                    ..Default::default()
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
        let rules = config["route"]["rules"].as_array().unwrap();
        assert!(rules.iter().any(|rule| {
            rule["inbound"] == "tun-in" && rule["port"] == 53 && rule["action"] == "hijack-dns"
        }));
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
                    ..Default::default()
                },
            )
            .unwrap();
        let config: serde_json::Value = serde_json::from_slice(&out).unwrap();
        let rules = config["route"]["rules"].as_array().unwrap();
        assert_eq!(rules[0]["inbound"], "tun-in");
        assert_eq!(rules[0]["port"], 53);
        assert_eq!(rules[0]["action"], "hijack-dns");
        let rule = rules
            .iter()
            .find(|rule| rule.get("outbound").and_then(serde_json::Value::as_str) == Some("DIRECT"))
            .unwrap();
        assert_eq!(rule["inbound"], "tun-in");
        assert_eq!(rule["domain"], serde_json::json!(["edge.example.com"]));
        assert_eq!(rule["ip_cidr"], serde_json::json!(["203.0.113.7/32"]));
    }

    const SPLIT_CONFIG: &str = r#"{
  "log": {"level": "info"},
  "inbounds": [{"type": "mixed", "tag": "mixed-in", "listen": "0.0.0.0", "listen_port": 7890}],
  "outbounds": [
    {"type": "selector", "tag": "Proxy", "outbounds": ["node", "DIRECT"]},
    {"type": "socks", "tag": "node", "server": "203.0.113.10", "server_port": 1080},
    {"type": "direct", "tag": "DIRECT"},
    {"type": "block", "tag": "REJECT"}
  ],
  "route": {
    "rules": [
      {"inbound": "mixed-in", "action": "sniff"},
      {"ip_is_private": true, "outbound": "DIRECT"},
      {"rule_set": ["cn-domains"], "action": "route", "outbound": "DIRECT"},
      {"rule_set": ["cn-ips"], "action": "route", "outbound": "DIRECT"},
      {"rule_set": ["ads"], "action": "route", "outbound": "REJECT"}
    ],
    "rule_set": [
      {"type": "remote", "tag": "cn-domains", "format": "binary", "url": "https://edge.example.com/rules/cn-domains.srs", "update_interval": "7d"},
      {"type": "remote", "tag": "cn-ips", "format": "binary", "url": "https://edge.example.com/rules/cn-ips.srs", "update_interval": "7d"},
      {"type": "remote", "tag": "ads", "format": "binary", "url": "https://edge.example.com/rules/ads.srs", "update_interval": "7d"}
    ],
    "default_http_client": "ruleset",
    "final": "Proxy"
  },
  "http_clients": [{"tag": "ruleset", "detour": "DIRECT"}]
}"#;

    #[test]
    fn prepare_tun_smart_keeps_split_rules_and_splits_cn_dns() {
        let engine = get("sing-box").unwrap();
        let out = engine
            .prepare(
                SPLIT_CONFIG.as_bytes(),
                Options {
                    mode: Mode::Tun,
                    routing: RoutingMode::Smart,
                    ..Default::default()
                },
            )
            .unwrap();
        let config: serde_json::Value = serde_json::from_slice(&out).unwrap();
        assert_eq!(config["route"]["final"], "Proxy");
        assert_eq!(config["route"]["rule_set"].as_array().unwrap().len(), 3);
        let route_rules = config["route"]["rules"].as_array().unwrap();
        assert!(
            route_rules
                .iter()
                .any(|rule| rule["rule_set"] == serde_json::json!(["cn-domains"])
                    && rule["outbound"] == "DIRECT")
        );
        assert!(
            route_rules
                .iter()
                .any(|rule| rule["action"] == "sniff" && rule["inbound"] == "tun-in")
        );
        let dns_rules = config["dns"]["rules"].as_array().unwrap();
        assert!(
            dns_rules
                .iter()
                .any(|rule| rule["rule_set"] == "cn-domains" && rule["server"] == "local")
        );
        assert_eq!(config["dns"]["final"], "remote");

        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("split.json");
        fs::write(&path, out).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
        engine.check(&path).unwrap();
    }

    #[test]
    fn prepare_tun_global_removes_rule_sets_and_routes_everything_to_proxy() {
        let engine = get("sing-box").unwrap();
        let out = engine
            .prepare(
                SPLIT_CONFIG.as_bytes(),
                Options {
                    mode: Mode::Tun,
                    routing: RoutingMode::Global,
                    ..Default::default()
                },
            )
            .unwrap();
        let config: serde_json::Value = serde_json::from_slice(&out).unwrap();
        assert_eq!(config["route"]["final"], "Proxy");
        assert!(config["route"].get("rule_set").is_none());
        assert!(config.get("http_clients").is_none());
        let rules = config["route"]["rules"].as_array().unwrap();
        assert!(!rules.iter().any(|rule| rule.get("rule_set").is_some()));
        assert!(rules.iter().any(|rule| rule["action"] == "sniff"));
        assert!(rules.iter().any(|rule| rule["action"] == "hijack-dns"));
        assert!(rules.iter().any(|rule| rule["outbound"] == "DIRECT"
            && rule["ip_cidr"] == serde_json::json!(["203.0.113.10/32"])));
        assert_eq!(config["dns"]["final"], "remote");
        assert!(config["dns"]["rules"].as_array().unwrap().is_empty());
    }

    #[test]
    fn prepare_tun_direct_uses_direct_final_and_local_dns() {
        let engine = get("sing-box").unwrap();
        let out = engine
            .prepare(
                SPLIT_CONFIG.as_bytes(),
                Options {
                    mode: Mode::Tun,
                    routing: RoutingMode::Direct,
                    ..Default::default()
                },
            )
            .unwrap();
        let config: serde_json::Value = serde_json::from_slice(&out).unwrap();
        assert_eq!(config["route"]["final"], "DIRECT");
        assert!(config["route"].get("rule_set").is_none());
        assert_eq!(config["dns"]["final"], "local");
        assert_eq!(config["dns"]["servers"].as_array().unwrap().len(), 1);
        assert_eq!(config["dns"]["servers"][0]["tag"], "local");
        let rules = config["route"]["rules"].as_array().unwrap();
        assert!(!rules.iter().any(|rule| rule.get("rule_set").is_some()));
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
                        ..Default::default()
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
    fn custom_rules_normalize_insert_after_sniff_and_override_modes() {
        let custom = vec![
            CustomRule::parse("domain_suffix", ".Example.COM", "direct").unwrap(),
            CustomRule::parse("domain", "ads.example.com", "reject").unwrap(),
            CustomRule::parse("ip_cidr", "203.0.113.7", "proxy").unwrap(),
        ];
        assert_eq!(custom[0].value, "example.com");
        assert_eq!(custom[2].value, "203.0.113.7/32");
        assert!(CustomRule::parse("domain", "bad domain", "direct").is_err());
        assert!(CustomRule::parse("domain_suffix", "bad..example", "direct").is_err());
        assert!(CustomRule::parse("ip_cidr", "203.0.113.7/33", "direct").is_err());
        assert!(CustomRule::parse("domain", "example.com", "bogus").is_err());
        let engine = get("sing-box").unwrap();
        let out = engine
            .prepare(
                SPLIT_CONFIG.as_bytes(),
                Options {
                    mode: Mode::Tun,
                    routing: RoutingMode::Smart,
                    custom_rules: custom.clone(),
                    ..Default::default()
                },
            )
            .unwrap();
        let config: serde_json::Value = serde_json::from_slice(&out).unwrap();
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("custom-rules.json");
        fs::write(&path, &out).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
        engine.check(&path).unwrap();
        let rules = config["route"]["rules"].as_array().unwrap();
        let sniff = rules
            .iter()
            .position(|rule| rule["action"] == "sniff")
            .unwrap();
        assert_eq!(
            rules[sniff + 1]["domain_suffix"],
            serde_json::json!(["example.com"])
        );
        assert_eq!(rules[sniff + 1]["outbound"], "DIRECT");
        assert_eq!(
            rules[sniff + 2]["domain"],
            serde_json::json!(["ads.example.com"])
        );
        assert_eq!(rules[sniff + 2]["outbound"], "REJECT");
        assert_eq!(
            rules[sniff + 3]["ip_cidr"],
            serde_json::json!(["203.0.113.7/32"])
        );
        assert_eq!(rules[sniff + 3]["outbound"], "Proxy");
        let cn = rules
            .iter()
            .position(|rule| rule["rule_set"] == serde_json::json!(["cn-domains"]))
            .unwrap();
        assert!(cn > sniff + 3);

        let global = engine
            .prepare(
                SPLIT_CONFIG.as_bytes(),
                Options {
                    mode: Mode::Tun,
                    routing: RoutingMode::Global,
                    custom_rules: vec![
                        CustomRule::parse("domain", "direct.example", "direct").unwrap(),
                    ],
                    ..Default::default()
                },
            )
            .unwrap();
        let global_config: serde_json::Value = serde_json::from_slice(&global).unwrap();
        assert!(
            global_config["route"]["rules"]
                .as_array()
                .unwrap()
                .iter()
                .any(
                    |rule| rule["domain"] == serde_json::json!(["direct.example"])
                        && rule["outbound"] == "DIRECT"
                )
        );

        let direct = engine
            .prepare(
                SPLIT_CONFIG.as_bytes(),
                Options {
                    mode: Mode::Tun,
                    routing: RoutingMode::Direct,
                    custom_rules: vec![
                        CustomRule::parse("domain", "proxy.example", "proxy").unwrap(),
                    ],
                    ..Default::default()
                },
            )
            .unwrap();
        let direct_config: serde_json::Value = serde_json::from_slice(&direct).unwrap();
        assert_eq!(direct_config["route"]["final"], "DIRECT");
        assert!(
            direct_config["route"]["rules"]
                .as_array()
                .unwrap()
                .iter()
                .any(
                    |rule| rule["domain"] == serde_json::json!(["proxy.example"])
                        && rule["outbound"] == "Proxy"
                )
        );
    }

    #[test]
    fn prepare_tun_supports_dns_modes_and_custom_doh() {
        let engine = get("sing-box").unwrap();
        let smart = |dns: DnsConfig| {
            let out = engine
                .prepare(
                    SPLIT_CONFIG.as_bytes(),
                    Options {
                        mode: Mode::Tun,
                        routing: RoutingMode::Smart,
                        dns,
                        ..Default::default()
                    },
                )
                .unwrap();
            serde_json::from_slice::<serde_json::Value>(&out).unwrap()
        };
        let auto = smart(DnsConfig::default());
        assert_eq!(auto["dns"]["final"], "remote");
        assert_eq!(auto["dns"]["servers"][0]["type"], "https");
        assert_eq!(auto["dns"]["servers"][0]["server"], "1.1.1.1");
        assert_eq!(auto["dns"]["servers"][0]["server_port"], 443);
        assert_eq!(auto["dns"]["servers"][0]["detour"], "Proxy");
        assert_eq!(auto["dns"]["rules"][0]["rule_set"], "cn-domains");

        let remote = smart(DnsConfig::parse("remote", "https://dns.google/dns-query").unwrap());
        assert_eq!(remote["dns"]["final"], "remote");
        assert!(remote["dns"]["rules"].as_array().unwrap().is_empty());
        assert_eq!(remote["dns"]["servers"][0]["server"], "dns.google");
        assert_eq!(remote["dns"]["servers"][0]["path"], "/dns-query");
        assert_eq!(remote["dns"]["servers"][0]["domain_resolver"], "local");

        let local = smart(DnsConfig::parse("local", "").unwrap());
        assert_eq!(local["dns"]["final"], "local");
        assert_eq!(local["dns"]["servers"].as_array().unwrap().len(), 1);
        assert_eq!(local["dns"]["servers"][0]["tag"], "local");
        assert!(local["dns"]["rules"].as_array().unwrap().is_empty());

        let fakeip = smart(DnsConfig::parse("fakeip", "").unwrap());
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("fakeip.json");
        fs::write(&path, serde_json::to_vec(&fakeip).unwrap()).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
        engine.check(&path).unwrap();
        assert_eq!(fakeip["dns"]["final"], "remote");
        let tags: Vec<_> = fakeip["dns"]["servers"]
            .as_array()
            .unwrap()
            .iter()
            .map(|server| server["tag"].as_str().unwrap())
            .collect();
        assert_eq!(tags, vec!["remote", "fakeip", "local"]);
        let dns_rules = fakeip["dns"]["rules"].as_array().unwrap();
        assert_eq!(dns_rules[0]["rule_set"], "cn-domains");
        assert_eq!(dns_rules[1]["query_type"], serde_json::json!(["A", "AAAA"]));
        assert_eq!(dns_rules[1]["server"], "fakeip");
        assert!(DnsConfig::parse("remote", "http://1.1.1.1/dns-query").is_err());
        assert!(DnsConfig::parse("remote", "https://user:pass@dns.example/dns-query").is_err());
        assert!(DnsConfig::parse("bogus", "").is_err());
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
        assert!(config.get("experimental").is_none());
        assert_eq!(config["dns"]["final"], "dns-local");
        assert_eq!(config["dns"]["servers"][0]["server"], "203.0.113.53");
        let inbounds = config["inbounds"].as_array().unwrap();
        assert_eq!(inbounds.len(), 2);
        assert_eq!(inbounds[0]["tag"], "mixed-in");
        assert_eq!(inbounds[0]["listen"], "127.0.0.1");
        assert_eq!(inbounds[1]["type"], "tun");
        let rules = config["route"]["rules"].as_array().unwrap();
        assert_eq!(rules[0]["inbound"], "easynet-tun-in");
        assert_eq!(rules[0]["port"], 53);
        assert_eq!(rules[0]["action"], "hijack-dns");
        assert_eq!(rules[1]["outbound"], "DIRECT");
        assert_eq!(
            rules[2]["inbound"],
            serde_json::json!(["mixed-in", "easynet-tun-in"])
        );
        assert_eq!(rules[3]["outbound"], "node");
        assert_eq!(config["route"]["final"], "Proxy");
        if SingBox::is_available() {
            let engine = get("sing-box").unwrap();
            let temp = tempfile::tempdir().unwrap();
            let path = temp.path().join("imported.json");
            fs::write(&path, prepared).unwrap();
            engine.check(&path).unwrap();
        }
    }

    #[test]
    fn prepare_imported_strips_dangerous_sections_and_loopbacks() {
        let source = r#"{
  "services": [{"type": "ssh-server"}],
  "experimental": {"clash_api": {"external_controller": "0.0.0.0:9090"}},
  "inbounds": [
    {"type": "mixed", "tag": "local", "listen": "0.0.0.0", "listen_port": 7890},
    {"type": "tun", "tag": "imported-tun", "auto_route": true},
    {"type": "socks", "tag": "socks", "listen_port": 7891},
    {"type": "http", "tag": "missing-port"}
  ],
  "outbounds": [
    {"type": "selector", "tag": "Proxy", "outbounds": ["node"]},
    {"type": "hysteria2", "tag": "node", "server": "edge.example.com", "server_port": 443, "password": "x",
     "tls": {"enabled": true, "server_name": "edge.example.com"}}
  ],
  "route": {"rule_set": [{"tag": "bad", "type": "remote", "url": "http://127.0.0.1/"}],
    "default_http_client": "ruleset", "final": "Proxy",
    "rules": [{"rule_set": "bad", "outbound": "Proxy"}, {"domain": ["example.com"], "outbound": "node"}]},
  "http_clients": [{"tag": "ruleset", "detour": "DIRECT"}]
}"#;
        let prepared = prepare_imported_tun(source.as_bytes()).unwrap();
        let config: serde_json::Value = serde_json::from_slice(&prepared).unwrap();
        assert!(config.get("services").is_none());
        assert!(config.get("experimental").is_none());
        assert!(config["route"].get("rule_set").is_none());
        assert!(config["route"].get("default_http_client").is_none());
        assert!(config.get("http_clients").is_none());
        let rules = config["route"]["rules"].as_array().unwrap();
        assert_eq!(rules.len(), 3);
        assert_eq!(rules[0]["action"], "hijack-dns");
        assert_eq!(rules[0]["inbound"], "easynet-tun-in");
        let inbounds = config["inbounds"].as_array().unwrap();
        assert_eq!(inbounds.len(), 3);
        assert!(inbounds[0..2].iter().all(|i| i["listen"] == "127.0.0.1"));
        assert_eq!(inbounds[2]["type"], "tun");
        assert_eq!(inbounds[2]["tag"], "easynet-tun-in");
    }

    #[test]
    fn prepare_imported_rejects_insecure_tls() {
        let source = r#"{
  "outbounds": [
    {"type": "hysteria2", "tag": "node", "server": "edge.example.com", "server_port": 443, "password": "x",
     "tls": {"enabled": true, "server_name": "edge.example.com", "insecure": true}}
  ],
  "route": {"final": "node"}
}"#;
        let error = prepare_imported_tun(source.as_bytes()).unwrap_err().0;
        assert!(error.contains("证书校验"), "{error}");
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
