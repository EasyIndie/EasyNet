//! Format sniffing, protocol safety filtering and sing-box profile rendering
//! for imported subscriptions.

use std::collections::{HashMap, HashSet};

use base64::Engine as _;
use base64::engine::general_purpose::{STANDARD, STANDARD_NO_PAD, URL_SAFE, URL_SAFE_NO_PAD};
use percent_encoding::percent_decode_str;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use url::Url;

use super::{ProfileError, ProfileNode};

pub const FORMAT_SINGBOX: &str = "singbox";
pub const FORMAT_CLASH: &str = "clash";
pub const FORMAT_URI: &str = "uri";
pub const ENGINE_SINGBOX: &str = "sing-box";

const SS_2022_METHODS: [&str; 3] = [
    "2022-blake3-aes-128-gcm",
    "2022-blake3-aes-256-gcm",
    "2022-blake3-chacha20-poly1305",
];
const SS_CAUTION: &str =
    "Shadowsocks 2022 加密安全，但抗 DPI/主动探测能力弱于 TLS/QUIC，不建议在严格审查网络使用";
const UNSUPPORTED_PROTOCOL: &str =
    "协议暂不支持（首期仅支持 VLESS+Reality、Hysteria2、Shadowsocks 2022）";
const XHTTP_UNSUPPORTED: &str = "VLESS XHTTP 传输当前 sing-box 引擎不支持连接";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ParsedProfile {
    pub format: String,
    pub engine: String,
    pub nodes: Vec<ProfileNode>,
    pub warnings: Vec<String>,
    pub config: Value,
    pub selected_node_id: String,
}

#[derive(Debug, Clone)]
struct ParsedNode {
    node: ProfileNode,
    outbound: Option<Value>,
}

pub fn detect_format(raw: &str) -> Result<&'static str, ProfileError> {
    let text = raw.trim_start_matches('\u{feff}').trim();
    if text.is_empty() {
        return Err(ProfileError::InvalidData("订阅内容为空".into()));
    }
    if text.starts_with('{') || text.starts_with('[') {
        let value: Value = serde_json::from_str(text)
            .map_err(|error| ProfileError::InvalidData(format!("JSON 解析失败：{error}")))?;
        if let Some(object) = value.as_object() {
            if ["outbounds", "inbounds", "route", "dns", "experimental"]
                .iter()
                .any(|key| object.contains_key(*key))
            {
                return Ok(FORMAT_SINGBOX);
            }
            if object.contains_key("proxies") || object.contains_key("proxy-groups") {
                return Ok(FORMAT_CLASH);
            }
        }
        return Err(ProfileError::InvalidData(
            "format_unsupported: 无法识别 JSON 订阅格式".into(),
        ));
    }
    if let Ok(value) = serde_yaml::from_str::<serde_yaml::Value>(text)
        && let Some(map) = value.as_mapping()
    {
        let has = |key: &str| map.contains_key(serde_yaml::Value::String(key.to_string()));
        if has("proxies") || has("proxy-groups") {
            return Ok(FORMAT_CLASH);
        }
    }
    if text.contains("://") {
        return Ok(FORMAT_URI);
    }
    if decode_base64_maybe(text).is_some() {
        return Ok(FORMAT_URI);
    }
    Err(ProfileError::InvalidData(
        "format_unsupported: 仅支持 sing-box JSON、Clash YAML 子集与 URI/Base64 URI 订阅".into(),
    ))
}

pub fn parse_source(raw: &str, selected: Option<&str>) -> Result<ParsedProfile, ProfileError> {
    let format = detect_format(raw)?;
    parse_with_format(raw, format, selected)
}

pub fn parse_with_format(
    raw: &str,
    format: &str,
    selected: Option<&str>,
) -> Result<ParsedProfile, ProfileError> {
    match format {
        FORMAT_SINGBOX => parse_singbox(raw, selected),
        FORMAT_CLASH => parse_clash(raw, selected),
        FORMAT_URI => parse_uri_list(raw, selected),
        other => Err(ProfileError::InvalidData(format!(
            "format_unsupported: {other}"
        ))),
    }
}

fn decode_base64_maybe(text: &str) -> Option<String> {
    let compact: String = text.chars().filter(|ch| !ch.is_whitespace()).collect();
    if compact.is_empty() {
        return None;
    }
    for engine in [&STANDARD, &STANDARD_NO_PAD, &URL_SAFE, &URL_SAFE_NO_PAD] {
        if let Ok(bytes) = engine.decode(compact.as_bytes())
            && let Ok(decoded) = String::from_utf8(bytes)
            && decoded.contains("://")
        {
            return Some(decoded);
        }
    }
    None
}

fn percent_decode(value: &str) -> String {
    percent_decode_str(value).decode_utf8_lossy().to_string()
}

fn unique_tag(name: &str, used: &mut HashSet<String>) -> String {
    let base = name.trim();
    let base = if base.is_empty() { "node" } else { base };
    if used.insert(base.to_string()) {
        return base.to_string();
    }
    for index in 2..10_000 {
        let candidate = format!("{base} ({index})");
        if used.insert(candidate.clone()) {
            return candidate;
        }
    }
    format!("{base} (dup)")
}

fn profile_node(
    tag: &str,
    protocol: &str,
    supported: bool,
    risk: &str,
    risk_reason: &str,
) -> ProfileNode {
    ProfileNode {
        id: tag.to_string(),
        name: tag.to_string(),
        protocol: protocol.to_string(),
        supported,
        risk: risk.to_string(),
        risk_reason: risk_reason.to_string(),
        country_code: crate::geo::country_code_from_flag(tag).unwrap_or_default(),
        country: String::new(),
    }
}

fn skipped_node(tag: &str, protocol: &str, reason: &str) -> ParsedNode {
    ParsedNode {
        node: profile_node(tag, protocol, false, "unsupported", reason),
        outbound: None,
    }
}

fn supported_node(
    tag: &str,
    protocol: &str,
    risk: &str,
    reason: &str,
    outbound: Value,
) -> ParsedNode {
    ParsedNode {
        node: profile_node(tag, protocol, true, risk, reason),
        outbound: Some(outbound),
    }
}

#[allow(clippy::too_many_arguments)]
fn build_vless(
    tag: &str,
    server: String,
    port: u16,
    uuid: String,
    flow: String,
    network: &str,
    security: &str,
    sni: String,
    fingerprint: String,
    public_key: String,
    short_id: String,
    path: String,
    host: String,
    service_name: String,
    alpn: Vec<String>,
) -> ParsedNode {
    if network.eq_ignore_ascii_case("xhttp") {
        return skipped_node(tag, "vless", XHTTP_UNSUPPORTED);
    }
    if !matches!(security, "tls" | "reality") {
        return ParsedNode {
            node: profile_node(
                tag,
                "vless",
                false,
                "unsafe",
                "不安全：VLESS 未启用 TLS/REALITY，拒绝连接",
            ),
            outbound: None,
        };
    }
    if security == "reality" && public_key.trim().is_empty() {
        return ParsedNode {
            node: profile_node(
                tag,
                "vless",
                false,
                "unsafe",
                "不安全：REALITY 缺少 public_key",
            ),
            outbound: None,
        };
    }
    if server.trim().is_empty() || port == 0 || uuid.trim().is_empty() {
        return skipped_node(tag, "vless", "VLESS 节点字段不完整");
    }
    let mut outbound = json!({
        "type": "vless",
        "tag": tag,
        "server": server.trim(),
        "server_port": port,
        "uuid": uuid.trim(),
    });
    if !flow.trim().is_empty() {
        outbound["flow"] = json!(flow.trim());
    }
    let sni = if sni.trim().is_empty() {
        server.trim().to_string()
    } else {
        sni.trim().to_string()
    };
    let fp = if fingerprint.trim().is_empty() {
        "chrome".to_string()
    } else {
        fingerprint.trim().to_string()
    };
    let mut tls = json!({
        "enabled": true,
        "server_name": sni,
        "utls": {"enabled": true, "fingerprint": fp},
    });
    if !alpn.is_empty() {
        tls["alpn"] = json!(alpn);
    }
    if security == "reality" {
        tls["reality"] = json!({
            "enabled": true,
            "public_key": public_key.trim(),
            "short_id": short_id.trim(),
        });
    }
    outbound["tls"] = tls;
    match network.to_ascii_lowercase().as_str() {
        "tcp" | "" => {}
        "ws" => {
            let mut transport = json!({
                "type": "ws",
                "path": if path.is_empty() { "/" } else { path.as_str() },
            });
            if !host.trim().is_empty() {
                transport["headers"] = json!({"Host": host.trim()});
            }
            outbound["transport"] = transport;
        }
        "grpc" => {
            outbound["transport"] = json!({
                "type": "grpc",
                "service_name": service_name,
            });
        }
        "http" => {
            let mut transport = json!({
                "type": "http",
                "path": if path.is_empty() { "/" } else { path.as_str() },
            });
            if !host.trim().is_empty() {
                transport["host"] = json!([host.trim()]);
            }
            outbound["transport"] = transport;
        }
        "httpupgrade" => {
            let mut transport = json!({
                "type": "httpupgrade",
                "path": if path.is_empty() { "/" } else { path.as_str() },
            });
            if !host.trim().is_empty() {
                transport["host"] = json!(host.trim());
            }
            outbound["transport"] = transport;
        }
        other => {
            return skipped_node(tag, "vless", &format!("VLESS 传输方式暂不支持：{other}"));
        }
    }
    supported_node(tag, "vless", "recommended", "", outbound)
}

#[allow(clippy::too_many_arguments)]
fn build_hysteria2(
    tag: &str,
    server: String,
    port: u16,
    password: String,
    sni: String,
    insecure: bool,
    obfs: String,
    obfs_password: String,
    server_ports: Vec<String>,
    alpn: Vec<String>,
    hop_interval: String,
    hop_interval_max: String,
) -> ParsedNode {
    if server.trim().is_empty() || port == 0 {
        return skipped_node(tag, "hysteria2", "Hysteria2 节点字段不完整");
    }
    if insecure {
        return ParsedNode {
            node: profile_node(
                tag,
                "hysteria2",
                false,
                "unsafe",
                "不安全：节点关闭了 TLS 证书校验，拒绝连接",
            ),
            outbound: None,
        };
    }
    let mut outbound = json!({
        "type": "hysteria2",
        "tag": tag,
        "server": server.trim(),
        "server_port": port,
        "password": password,
    });
    if !server_ports.is_empty() {
        outbound["server_ports"] = json!(server_ports);
    }
    if !hop_interval.is_empty() {
        outbound["hop_interval"] = json!(hop_interval);
    }
    if !hop_interval_max.is_empty() {
        outbound["hop_interval_max"] = json!(hop_interval_max);
    }
    let obfs_type = obfs.trim().to_ascii_lowercase();
    if !obfs_type.is_empty() && obfs_type != "none" {
        outbound["obfs"] = json!({
            "type": obfs_type,
            "password": obfs_password,
        });
    }
    let sni = if sni.trim().is_empty() {
        server.trim().to_string()
    } else {
        sni.trim().to_string()
    };
    let mut tls = json!({
        "enabled": true,
        "server_name": sni,
        "insecure": insecure,
    });
    if !alpn.is_empty() {
        tls["alpn"] = json!(alpn);
    }
    outbound["tls"] = tls;
    supported_node(tag, "hysteria2", "recommended", "", outbound)
}

fn build_shadowsocks(
    tag: &str,
    server: String,
    port: u16,
    method: String,
    password: String,
    plugin: String,
) -> ParsedNode {
    if !plugin.trim().is_empty() {
        return skipped_node(tag, "shadowsocks", "Shadowsocks 插件暂不支持");
    }
    let method = method.trim().to_ascii_lowercase();
    if !SS_2022_METHODS.contains(&method.as_str()) {
        return ParsedNode {
            node: profile_node(
                tag,
                "shadowsocks",
                false,
                "unsafe",
                "不安全：仅支持 Shadowsocks 2022 系列加密方式",
            ),
            outbound: None,
        };
    }
    if server.trim().is_empty() || port == 0 || password.is_empty() {
        return skipped_node(tag, "shadowsocks", "Shadowsocks 节点字段不完整");
    }
    let outbound = json!({
        "type": "shadowsocks",
        "tag": tag,
        "server": server.trim(),
        "server_port": port,
        "method": method,
        "password": password,
    });
    supported_node(tag, "shadowsocks", "caution", SS_CAUTION, outbound)
}

fn parse_uri_list(raw: &str, selected: Option<&str>) -> Result<ParsedProfile, ProfileError> {
    let text = decode_base64_maybe(raw).unwrap_or_else(|| raw.to_string());
    let mut used = HashSet::new();
    let mut warnings = Vec::new();
    let mut parsed_nodes = Vec::new();
    for (index, line) in text.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        match parse_uri_line(line, index + 1, &mut used) {
            Ok(node) => parsed_nodes.push(node),
            Err(reason) => warnings.push(format!("第 {} 行已跳过：{reason}", index + 1)),
        }
    }
    build_generated_profile(parsed_nodes, warnings, selected, FORMAT_URI)
}

fn parse_uri_line(
    line: &str,
    line_no: usize,
    used: &mut HashSet<String>,
) -> Result<ParsedNode, String> {
    let raw_scheme = line
        .split_once("://")
        .map(|(scheme, _)| scheme.to_ascii_lowercase())
        .unwrap_or_default();
    if matches!(
        raw_scheme.as_str(),
        "vmess" | "trojan" | "tuic" | "wireguard" | "wg" | "hysteria" | "anytls"
    ) {
        let fragment = line
            .split_once('#')
            .map(|(_, fragment)| percent_decode(fragment))
            .unwrap_or_default();
        let name = if fragment.trim().is_empty() {
            format!("{raw_scheme}-{line_no}")
        } else {
            fragment
        };
        let tag = unique_tag(&name, used);
        return Ok(skipped_node(&tag, &raw_scheme, UNSUPPORTED_PROTOCOL));
    }
    let url = Url::parse(line).map_err(|_| "无效 URI".to_string())?;
    let scheme = url.scheme().to_ascii_lowercase();
    let host = url
        .host_str()
        .map(|host| host.trim_matches(['[', ']']).to_string())
        .filter(|host| !host.is_empty())
        .ok_or_else(|| "缺少服务器地址".to_string())?;
    let port = url
        .port()
        .filter(|port| *port > 0)
        .ok_or_else(|| "缺少端口".to_string())?;
    let fragment = url.fragment().map(percent_decode).unwrap_or_default();
    let fallback_name = format!("{scheme}-{line_no}");
    let raw_name = if fragment.trim().is_empty() {
        fallback_name
    } else {
        fragment
    };
    let tag = unique_tag(&raw_name, used);
    let query: HashMap<String, String> = url
        .query_pairs()
        .map(|(key, value)| (key.to_ascii_lowercase(), value.to_string()))
        .collect();
    let get = |key: &str| query.get(key).map(String::as_str).unwrap_or("");
    match scheme.as_str() {
        "vless" => {
            let uuid = percent_decode(url.username());
            let network = if get("type").is_empty() {
                "tcp"
            } else {
                get("type")
            };
            let security = if get("security").is_empty() {
                "none"
            } else {
                get("security")
            };
            let sni = if !get("sni").is_empty() {
                get("sni")
            } else {
                get("peer")
            };
            let pbk = if !get("pbk").is_empty() {
                get("pbk")
            } else {
                get("publickey")
            };
            let sid = if !get("sid").is_empty() {
                get("sid")
            } else {
                get("shortid")
            };
            let alpn = get("alpn")
                .split(',')
                .map(str::trim)
                .filter(|x| !x.is_empty())
                .map(str::to_string)
                .collect();
            Ok(build_vless(
                &tag,
                host,
                port,
                uuid,
                get("flow").to_string(),
                network,
                &security.to_ascii_lowercase(),
                sni.to_string(),
                get("fp").to_string(),
                pbk.to_string(),
                sid.to_string(),
                get("path").to_string(),
                get("host").to_string(),
                if !get("servicename").is_empty() {
                    get("servicename")
                } else {
                    get("service_name")
                }
                .to_string(),
                alpn,
            ))
        }
        "hysteria2" | "hy2" => {
            let username = percent_decode(url.username());
            let password = if !username.is_empty() {
                username
            } else {
                percent_decode(url.password().unwrap_or(""))
            };
            let insecure = ["insecure", "allowinsecure", "skip-cert-verify"]
                .iter()
                .any(|key| matches!(get(key).to_ascii_lowercase().as_str(), "1" | "true" | "yes"));
            let mport = if !get("mport").is_empty() {
                get("mport")
            } else if !get("ports").is_empty() {
                get("ports")
            } else {
                get("porthopping")
            };
            let server_ports: Vec<String> = mport
                .split(',')
                .map(str::trim)
                .filter(|part| !part.is_empty())
                .map(|part| part.replace('-', ":"))
                .collect();
            let alpn = get("alpn")
                .split(',')
                .map(str::trim)
                .filter(|x| !x.is_empty())
                .map(str::to_string)
                .collect();
            Ok(build_hysteria2(
                &tag,
                host,
                port,
                password,
                get("sni").to_string(),
                insecure,
                get("obfs").to_string(),
                get("obfs-password").to_string(),
                server_ports,
                alpn,
                if get("porthopping-interval").is_empty() {
                    get("hop-interval").to_string()
                } else {
                    get("porthopping-interval")
                        .trim_end_matches('s')
                        .parse::<u64>()
                        .ok()
                        .map(|seconds| format!("{seconds}s"))
                        .unwrap_or_default()
                },
                String::new(),
            ))
        }
        "ss" => {
            let username = percent_decode(url.username());
            let password_part = url.password().map(percent_decode);
            let (method, password) = if let Some(password) = password_part {
                (username, password)
            } else if username.contains(':') {
                let (method, password) = username.split_once(':').unwrap();
                (method.to_string(), password.to_string())
            } else {
                let decoded = decode_base64_text(&username)
                    .ok_or_else(|| "Shadowsocks 用户信息无法解析".to_string())?;
                let (method, password) = decoded
                    .split_once(':')
                    .ok_or_else(|| "Shadowsocks 用户信息缺少 method:password".to_string())?;
                (method.to_string(), password.to_string())
            };
            Ok(build_shadowsocks(
                &tag,
                host,
                port,
                method,
                password,
                get("plugin").to_string(),
            ))
        }
        "vmess" | "trojan" | "tuic" | "wireguard" | "wg" | "hysteria" | "anytls" => {
            Ok(skipped_node(&tag, &scheme, UNSUPPORTED_PROTOCOL))
        }
        other => Err(format!("暂不支持的协议：{other}")),
    }
}

fn decode_base64_text(text: &str) -> Option<String> {
    let compact: String = text.chars().filter(|ch| !ch.is_whitespace()).collect();
    for engine in [&STANDARD, &STANDARD_NO_PAD, &URL_SAFE, &URL_SAFE_NO_PAD] {
        if let Ok(bytes) = engine.decode(compact.as_bytes())
            && let Ok(decoded) = String::from_utf8(bytes)
        {
            return Some(decoded);
        }
    }
    None
}

fn build_generated_profile(
    parsed_nodes: Vec<ParsedNode>,
    warnings: Vec<String>,
    selected: Option<&str>,
    format: &str,
) -> Result<ParsedProfile, ProfileError> {
    let supported: Vec<&ParsedNode> = parsed_nodes
        .iter()
        .filter(|node| node.node.supported && node.outbound.is_some())
        .collect();
    if supported.is_empty() {
        let reasons: Vec<String> = parsed_nodes
            .iter()
            .filter(|node| !node.node.supported)
            .take(3)
            .map(|node| format!("{}: {}", node.node.name, node.node.risk_reason))
            .collect();
        let detail = if reasons.is_empty() {
            String::new()
        } else {
            format!("（{}）", reasons.join("；"))
        };
        return Err(ProfileError::InvalidData(format!(
            "no_supported_nodes: 没有安全且当前引擎支持的节点{detail}"
        )));
    }
    let selected_id = selected
        .filter(|id| supported.iter().any(|node| node.node.id == *id))
        .map(str::to_string)
        .unwrap_or_else(|| supported[0].node.id.clone());
    let node_tags: Vec<String> = supported.iter().map(|node| node.node.id.clone()).collect();
    let mut members = node_tags.clone();
    members.push("DIRECT".to_string());
    let mut outbounds = vec![json!({
        "type": "selector",
        "tag": "Proxy",
        "outbounds": members,
        "default": selected_id,
    })];
    for node in &supported {
        if let Some(outbound) = &node.outbound {
            outbounds.push(outbound.clone());
        }
    }
    outbounds.push(json!({"type": "direct", "tag": "DIRECT"}));
    outbounds.push(json!({"type": "block", "tag": "REJECT"}));
    let config = json!({
        "log": {"level": "info"},
        "outbounds": outbounds,
        "route": {
            "rules": [
                {"action": "sniff"},
                {"ip_is_private": true, "outbound": "DIRECT"}
            ],
            "auto_detect_interface": true,
            "final": "Proxy"
        }
    });
    let nodes = parsed_nodes.into_iter().map(|node| node.node).collect();
    Ok(ParsedProfile {
        format: format.to_string(),
        engine: ENGINE_SINGBOX.to_string(),
        nodes,
        warnings,
        config,
        selected_node_id: selected_id,
    })
}

// ---------------------------------------------------------------------------
// Clash YAML subset
// ---------------------------------------------------------------------------

fn ystr<'a>(map: &'a serde_yaml::Mapping, key: &str) -> Option<&'a str> {
    map.get(serde_yaml::Value::String(key.to_string()))
        .and_then(|value| value.as_str())
}
fn ybool(map: &serde_yaml::Mapping, key: &str) -> bool {
    map.get(serde_yaml::Value::String(key.to_string()))
        .and_then(|value| value.as_bool())
        .unwrap_or(false)
}
fn ymap<'a>(map: &'a serde_yaml::Mapping, key: &str) -> Option<&'a serde_yaml::Mapping> {
    map.get(serde_yaml::Value::String(key.to_string()))
        .and_then(|value| value.as_mapping())
}
fn ylist(map: &serde_yaml::Mapping, key: &str) -> Vec<String> {
    map.get(serde_yaml::Value::String(key.to_string()))
        .and_then(|value| value.as_sequence())
        .map(|items| {
            items
                .iter()
                .filter_map(|item| item.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default()
}
fn ystring_or_number(value: Option<&serde_yaml::Value>) -> String {
    match value {
        Some(serde_yaml::Value::String(text)) => text.clone(),
        Some(serde_yaml::Value::Number(number)) => number.to_string(),
        _ => String::new(),
    }
}
fn yport(map: &serde_yaml::Mapping, key: &str) -> Option<u16> {
    let value = map.get(serde_yaml::Value::String(key.to_string()))?;
    match value {
        serde_yaml::Value::Number(number) => number.as_u64().and_then(|v| u16::try_from(v).ok()),
        serde_yaml::Value::String(text) => text.trim().parse::<u16>().ok(),
        _ => None,
    }
    .filter(|port| *port > 0)
}

fn parse_clash(raw: &str, selected: Option<&str>) -> Result<ParsedProfile, ProfileError> {
    let value: serde_yaml::Value = serde_yaml::from_str(raw)
        .map_err(|error| ProfileError::InvalidData(format!("Clash YAML 解析失败：{error}")))?;
    let root = value
        .as_mapping()
        .ok_or_else(|| ProfileError::InvalidData("Clash YAML 顶层必须是对象".into()))?;
    let mut warnings = Vec::new();
    let mut used = HashSet::new();
    let mut parsed_nodes = Vec::new();
    let mut proxy_name_to_tag = HashMap::new();
    if let Some(proxies) = root
        .get(serde_yaml::Value::String("proxies".to_string()))
        .and_then(|value| value.as_sequence())
    {
        for (index, proxy) in proxies.iter().enumerate() {
            let Some(map) = proxy.as_mapping() else {
                continue;
            };
            let raw_name = ystr(map, "name").unwrap_or("").to_string();
            let name = if raw_name.trim().is_empty() {
                format!("node-{}", index + 1)
            } else {
                raw_name.clone()
            };
            let kind = ystr(map, "type").unwrap_or("").trim().to_ascii_lowercase();
            let tag = unique_tag(&name, &mut used);
            let node = parse_clash_proxy(map, &kind, &tag);
            if let Some(mapped) = proxy_name_to_tag.get(&raw_name) {
                let _ = mapped;
            }
            if node.node.supported {
                proxy_name_to_tag.insert(name.clone(), tag.clone());
            }
            parsed_nodes.push(node);
        }
    }
    if parsed_nodes.is_empty() {
        return Err(ProfileError::InvalidData(
            "Clash 配置中没有 proxies 节点".into(),
        ));
    }

    struct Group {
        name: String,
        kind: String,
        members: Vec<String>,
        url: String,
        interval: u64,
        tolerance: u64,
    }
    let mut groups = Vec::new();
    if let Some(items) = root
        .get(serde_yaml::Value::String("proxy-groups".to_string()))
        .and_then(|value| value.as_sequence())
    {
        for item in items {
            let Some(map) = item.as_mapping() else {
                continue;
            };
            let Some(name) = ystr(map, "name").map(str::trim).filter(|n| !n.is_empty()) else {
                continue;
            };
            let kind = ystr(map, "type")
                .unwrap_or("select")
                .trim()
                .to_ascii_lowercase();
            let members = ylist(map, "proxies");
            let url = ystr(map, "url")
                .unwrap_or("https://www.gstatic.com/generate_204")
                .to_string();
            let interval = map
                .get(serde_yaml::Value::String("interval".to_string()))
                .and_then(|value| value.as_u64())
                .unwrap_or(300);
            let tolerance = map
                .get(serde_yaml::Value::String("tolerance".to_string()))
                .and_then(|value| value.as_u64())
                .unwrap_or(50);
            groups.push(Group {
                name: name.to_string(),
                kind,
                members,
                url,
                interval,
                tolerance,
            });
        }
    }
    let mut group_name_to_tag = HashMap::new();
    for group in &groups {
        let tag = unique_tag(&group.name, &mut used);
        group_name_to_tag.insert(group.name.clone(), tag);
    }
    let mut group_outbounds = Vec::new();
    for group in &groups {
        let tag = group_name_to_tag
            .get(&group.name)
            .cloned()
            .unwrap_or_default();
        let mut members = Vec::new();
        for member in &group.members {
            let member = member.trim();
            let resolved = if matches!(member, "DIRECT" | "REJECT") {
                Some(member.to_string())
            } else if let Some(tag) = proxy_name_to_tag.get(member) {
                Some(tag.clone())
            } else {
                group_name_to_tag.get(member).cloned()
            };
            match resolved {
                Some(tag) => {
                    if !members.contains(&tag) {
                        members.push(tag);
                    }
                }
                None => warnings.push(format!(
                    "已跳过代理组 {} 中不支持的成员：{member}",
                    group.name
                )),
            }
        }
        if members.is_empty() {
            warnings.push(format!("已跳过空代理组：{}", group.name));
            continue;
        }
        if group.kind == "select" {
            let default = members[0].clone();
            group_outbounds.push(json!({
                "type": "selector",
                "tag": tag,
                "outbounds": members,
                "default": default,
            }));
        } else {
            let interval = format!("{}s", group.interval.max(1));
            group_outbounds.push(json!({
                "type": "urltest",
                "tag": tag,
                "outbounds": members,
                "url": group.url,
                "interval": interval,
                "tolerance": group.tolerance,
            }));
        }
    }

    let supported: Vec<&ParsedNode> = parsed_nodes
        .iter()
        .filter(|node| node.node.supported && node.outbound.is_some())
        .collect();
    if supported.is_empty() {
        return Err(ProfileError::InvalidData(
            "no_supported_nodes: 没有安全且当前引擎支持的节点（仅支持 VLESS+Reality、Hysteria2、Shadowsocks 2022）".into(),
        ));
    }
    let node_tags: Vec<String> = supported.iter().map(|node| node.node.id.clone()).collect();
    let mut outbounds = group_outbounds.clone();
    for node in &supported {
        if let Some(outbound) = &node.outbound {
            outbounds.push(outbound.clone());
        }
    }
    outbounds.push(json!({"type": "direct", "tag": "DIRECT"}));
    outbounds.push(json!({"type": "block", "tag": "REJECT"}));

    let target_tag = |name: &str| -> Option<String> {
        let name = name.trim();
        if matches!(name, "DIRECT" | "REJECT") {
            return Some(name.to_string());
        }
        proxy_name_to_tag
            .get(name)
            .cloned()
            .or_else(|| group_name_to_tag.get(name).cloned())
    };
    let mut rules = Vec::new();
    let mut final_target: Option<String> = None;
    if let Some(rule_list) = root
        .get(serde_yaml::Value::String("rules".to_string()))
        .and_then(|value| value.as_sequence())
    {
        for item in rule_list {
            let Some(text) = item.as_str() else { continue };
            let parts: Vec<&str> = text.split(',').map(str::trim).collect();
            if parts.is_empty() {
                continue;
            }
            let kind = parts[0].to_ascii_uppercase();
            if kind == "MATCH" {
                if parts.len() >= 2 {
                    if let Some(target) = target_tag(parts[1]) {
                        final_target = Some(target);
                    } else {
                        warnings.push(format!("已跳过未知 MATCH 目标：{}", parts[1]));
                    }
                }
                continue;
            }
            if parts.len() < 3 {
                warnings.push(format!("已跳过无法解析的规则：{text}"));
                continue;
            }
            let value = parts[1];
            let target_name = parts[2];
            let Some(target) = target_tag(target_name) else {
                warnings.push(format!("已跳过未知出站规则：{text}"));
                continue;
            };
            let mut rule = Map::new();
            let mut inner = Map::new();
            match kind.as_str() {
                "DOMAIN" => {
                    inner.insert("domain".into(), json!([value]));
                }
                "DOMAIN-SUFFIX" => {
                    inner.insert("domain_suffix".into(), json!([value]));
                }
                "DOMAIN-KEYWORD" => {
                    inner.insert("domain_keyword".into(), json!([value]));
                }
                "IP-CIDR" | "IP-CIDR6" => {
                    inner.insert("ip_cidr".into(), json!([value]));
                }
                "GEOIP" | "GEOSITE" | "RULE-SET" | "PROCESS-NAME" | "PROCESS-PATH" | "DST-PORT"
                | "SRC-PORT" | "AND" | "OR" | "NOT" => {
                    warnings.push(format!("已跳过暂不支持的 Clash 规则：{text}"));
                    continue;
                }
                _ => {
                    warnings.push(format!("已跳过未知 Clash 规则：{text}"));
                    continue;
                }
            }
            for (key, val) in inner {
                rule.insert(key, val);
            }
            rule.insert("outbound".into(), json!(target));
            rules.push(Value::Object(rule));
        }
    }
    let mode = ystr(root, "mode")
        .unwrap_or("rule")
        .trim()
        .to_ascii_lowercase();
    let first_entry = group_outbounds
        .iter()
        .filter(|outbound| outbound.get("type").and_then(Value::as_str) == Some("selector"))
        .filter_map(|outbound| outbound.get("tag").and_then(Value::as_str))
        .find(|tag| *tag == "Proxy")
        .map(str::to_string)
        .or_else(|| {
            group_outbounds
                .iter()
                .filter_map(|outbound| outbound.get("tag").and_then(Value::as_str))
                .find(|tag| *tag != "Auto")
                .map(str::to_string)
        })
        .or_else(|| node_tags.first().cloned());
    if group_outbounds.is_empty() {
        let default = node_tags[0].clone();
        let mut members = node_tags.clone();
        members.push("DIRECT".into());
        group_outbounds.push(json!({
            "type": "selector",
            "tag": "Proxy",
            "outbounds": members,
            "default": default,
        }));
        outbounds.insert(0, group_outbounds[0].clone());
        group_name_to_tag.insert("Proxy".into(), "Proxy".into());
        final_target = Some("Proxy".into());
    }
    let default_final = first_entry
        .clone()
        .or_else(|| node_tags.first().cloned())
        .unwrap_or_else(|| "DIRECT".into());
    let final_target = match mode.as_str() {
        "direct" => "DIRECT".to_string(),
        "global" => first_entry.clone().unwrap_or(default_final),
        _ => final_target.unwrap_or(default_final),
    };
    let dns = parse_clash_dns(root, &mut warnings);
    let mut config = json!({
        "log": {"level": "info"},
        "outbounds": outbounds,
        "route": {
            "rules": rules,
            "final": final_target,
            "auto_detect_interface": true,
        }
    });
    if let Some(dns) = dns {
        config["dns"] = dns;
    }
    let selected_id = selected
        .filter(|id| supported.iter().any(|node| node.node.id == *id))
        .map(str::to_string)
        .unwrap_or_else(|| supported[0].node.id.clone());
    apply_selection(&mut config, &selected_id, &mut warnings);
    let nodes = parsed_nodes.into_iter().map(|node| node.node).collect();
    Ok(ParsedProfile {
        format: FORMAT_CLASH.to_string(),
        engine: ENGINE_SINGBOX.to_string(),
        nodes,
        warnings,
        config,
        selected_node_id: selected_id,
    })
}

fn parse_clash_proxy(map: &serde_yaml::Mapping, kind: &str, tag: &str) -> ParsedNode {
    let server = ystr(map, "server").unwrap_or("").to_string();
    let port = yport(map, "port").unwrap_or(0);
    match kind {
        "vless" => {
            let network = ystr(map, "network").unwrap_or("tcp");
            let tls = ybool(map, "tls");
            let reality = ymap(map, "reality-opts");
            let security = if reality.is_some() {
                "reality"
            } else if tls {
                "tls"
            } else {
                "none"
            };
            let sni = ystr(map, "servername")
                .or_else(|| ystr(map, "sni"))
                .unwrap_or("")
                .to_string();
            let pubkey = reality
                .and_then(|value| ystr(value, "public-key"))
                .unwrap_or("")
                .to_string();
            let short_id = reality
                .and_then(|value| ystr(value, "short-id"))
                .unwrap_or("")
                .to_string();
            let ws_opts = ymap(map, "ws-opts");
            let grpc_opts = ymap(map, "grpc-opts");
            let http_opts = ymap(map, "http-opts");
            let path = ystr(map, "path")
                .or_else(|| ws_opts.and_then(|value| ystr(value, "path")))
                .or_else(|| http_opts.and_then(|value| ystr(value, "path")))
                .unwrap_or("/")
                .to_string();
            let host = ystr(map, "host")
                .or_else(|| {
                    ws_opts
                        .and_then(|value| ymap(value, "headers"))
                        .and_then(|headers| ystr(headers, "Host").or_else(|| ystr(headers, "host")))
                })
                .unwrap_or("")
                .to_string();
            let service_name = grpc_opts
                .and_then(|value| ystr(value, "grpc-service-name"))
                .unwrap_or("")
                .to_string();
            let alpn = ylist(map, "alpn");
            let flow = ystr(map, "flow").unwrap_or("").to_string();
            let fp = ystr(map, "client-fingerprint").unwrap_or("").to_string();
            build_vless(
                tag,
                server,
                port,
                ystr(map, "uuid").unwrap_or("").to_string(),
                flow,
                network,
                security,
                sni,
                fp,
                pubkey,
                short_id,
                path,
                host,
                service_name,
                alpn,
            )
        }
        "hysteria2" | "hy2" => {
            let mut server_ports = Vec::new();
            if let Some(ports) = ystr(map, "ports").filter(|text| !text.is_empty()) {
                server_ports.push(ports.replace('-', ":"));
            }
            let hop_interval =
                ystring_or_number(map.get(serde_yaml::Value::String("hop-interval".into())))
                    .trim()
                    .parse::<u64>()
                    .ok()
                    .map(|seconds| format!("{seconds}s"))
                    .unwrap_or_default();
            let mut alpn = ylist(map, "alpn");
            if alpn.is_empty() {
                alpn = Vec::new();
            }
            build_hysteria2(
                tag,
                server,
                port,
                ystr(map, "password").unwrap_or("").to_string(),
                ystr(map, "sni")
                    .or_else(|| ystr(map, "servername"))
                    .unwrap_or("")
                    .to_string(),
                ybool(map, "skip-cert-verify"),
                ystr(map, "obfs").unwrap_or("").to_string(),
                ystr(map, "obfs-password").unwrap_or("").to_string(),
                server_ports,
                alpn,
                hop_interval,
                String::new(),
            )
        }
        "ss" | "shadowsocks" => build_shadowsocks(
            tag,
            server,
            port,
            ystr(map, "cipher")
                .or_else(|| ystr(map, "method"))
                .unwrap_or("")
                .to_string(),
            ystr(map, "password").unwrap_or("").to_string(),
            ystr(map, "plugin").unwrap_or("").to_string(),
        ),
        other => skipped_node(
            tag,
            if other.is_empty() { "unknown" } else { other },
            UNSUPPORTED_PROTOCOL,
        ),
    }
}

fn parse_clash_dns(root: &serde_yaml::Mapping, warnings: &mut Vec<String>) -> Option<Value> {
    let dns = ymap(root, "dns")?;
    if !ybool(dns, "enable") && !dns.contains_key(serde_yaml::Value::String("nameserver".into())) {
        return None;
    }
    let mut nameservers = ylist(dns, "nameserver");
    nameservers.extend(ylist(dns, "fallback"));
    if nameservers.is_empty() {
        return None;
    }
    let enhanced = ystr(dns, "enhanced-mode").unwrap_or("");
    if !enhanced.is_empty() && !enhanced.eq_ignore_ascii_case("redir-host") {
        warnings.push(format!(
            "已跳过暂不支持的 Clash DNS enhanced-mode：{enhanced}"
        ));
    }
    if dns.contains_key(serde_yaml::Value::String("nameserver-policy".into())) {
        warnings.push("已跳过暂不支持的 Clash DNS nameserver-policy".into());
    }
    let mut servers = Vec::new();
    let mut needs_local = false;
    for (index, raw) in nameservers.iter().enumerate() {
        let raw = raw.trim();
        if raw.is_empty()
            || raw.starts_with('#')
            || raw.contains("system")
            || raw.contains("dhcp://")
        {
            continue;
        }
        let parsed = if let Ok(url) = Url::parse(raw) {
            match url.scheme() {
                "udp" | "tcp" | "tls" | "https" => {
                    let host = url
                        .host_str()
                        .unwrap_or("")
                        .trim_matches(['[', ']'])
                        .to_string();
                    let port = url.port().unwrap_or(match url.scheme() {
                        "https" => 443,
                        "tls" => 853,
                        "udp" | "tcp" => 53,
                        _ => 53,
                    });
                    let kind = match url.scheme() {
                        "https" => "https",
                        other => other,
                    }
                    .to_string();
                    let path = url.path().to_string();
                    Some((kind, host, port, path))
                }
                _ => None,
            }
        } else if let Ok(url) = Url::parse(&format!("udp://{raw}")) {
            url.host_str().map(|host| {
                (
                    "udp".to_string(),
                    host.trim_matches(['[', ']']).to_string(),
                    url.port().unwrap_or(53),
                    String::new(),
                )
            })
        } else {
            None
        };
        let Some((kind, host, port, path)) = parsed else {
            warnings.push(format!("已跳过无法解析的 Clash DNS 服务器：{raw}"));
            continue;
        };
        if host.is_empty() {
            continue;
        }
        if host.parse::<std::net::IpAddr>().is_err() {
            needs_local = true;
        }
        let mut server = json!({
            "type": kind,
            "tag": format!("dns-{}", index + 1),
            "server": host,
            "server_port": port,
        });
        if kind == "https" && !path.is_empty() && path != "/" {
            server["path"] = json!(path);
        }
        if host.parse::<std::net::IpAddr>().is_err() {
            server["domain_resolver"] = json!("dns-local");
        }
        servers.push(server);
    }
    if servers.is_empty() {
        return None;
    }
    if needs_local {
        servers.push(json!({"type": "local", "tag": "dns-local"}));
    }
    let final_tag = servers[0]
        .get("tag")
        .and_then(Value::as_str)
        .unwrap_or("dns-1")
        .to_string();
    Some(json!({"servers": servers, "final": final_tag}))
}

// ---------------------------------------------------------------------------
// sing-box JSON
// ---------------------------------------------------------------------------

fn parse_singbox(raw: &str, selected: Option<&str>) -> Result<ParsedProfile, ProfileError> {
    let mut config: Value = serde_json::from_str(raw)
        .map_err(|error| ProfileError::InvalidData(format!("sing-box JSON 解析失败：{error}")))?;
    let mut warnings = crate::engine::sanitize_imported_config(&mut config)
        .map_err(|error| ProfileError::InvalidData(format!("配置校验失败：{error}")))?;
    let object = config
        .as_object_mut()
        .ok_or_else(|| ProfileError::InvalidData("sing-box 配置顶层必须是对象".into()))?;
    let mut used = HashSet::new();
    let mut nodes = Vec::new();
    let mut kept = Vec::new();
    let mut supported_tags = HashSet::new();
    let outbounds = object
        .remove("outbounds")
        .and_then(|value| value.as_array().cloned())
        .unwrap_or_default();
    for (index, outbound) in outbounds.into_iter().enumerate() {
        let kind = outbound
            .get("type")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_ascii_lowercase();
        if matches!(
            kind.as_str(),
            "selector" | "urltest" | "direct" | "block" | "dns"
        ) {
            kept.push(outbound);
            continue;
        }
        let tag = outbound
            .get("tag")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|tag| !tag.is_empty())
            .map(str::to_string)
            .unwrap_or_else(|| format!("{kind}-{}", index + 1));
        let tag = unique_tag(&tag, &mut used);
        let parsed = classify_singbox_outbound(&outbound, &kind, &tag);
        if parsed.node.supported && parsed.outbound.is_some() {
            supported_tags.insert(parsed.node.id.clone());
            kept.push(outbound);
        } else {
            warnings.push(format!(
                "已跳过节点 {}：{}",
                parsed.node.name, parsed.node.risk_reason
            ));
        }
        nodes.push(parsed.node);
    }
    if let Some(endpoints) = object.remove("endpoints")
        && let Some(items) = endpoints.as_array()
    {
        {
            for (index, endpoint) in items.iter().enumerate() {
                let kind = endpoint
                    .get("type")
                    .and_then(Value::as_str)
                    .unwrap_or("endpoint")
                    .to_string();
                let tag = endpoint
                    .get("tag")
                    .and_then(Value::as_str)
                    .unwrap_or("endpoint")
                    .to_string();
                let tag = unique_tag(&format!("{tag} ({kind})"), &mut used);
                let _ = index;
                nodes.push(skipped_node(&tag, &kind, UNSUPPORTED_PROTOCOL).node);
                warnings.push(format!("已跳过不支持的 endpoint：{tag}"));
            }
        }
    }
    // Remove unsupported node tags from selectors/urltests until stable.
    for _ in 0..8 {
        let available: HashSet<String> = kept
            .iter()
            .filter_map(|outbound| outbound.get("tag").and_then(Value::as_str))
            .map(str::to_string)
            .collect();
        let before = kept.len();
        kept.retain_mut(|outbound| {
            let kind = outbound.get("type").and_then(Value::as_str).unwrap_or("");
            if matches!(kind, "selector" | "urltest") {
                if let Some(members) = outbound
                    .get_mut("outbounds")
                    .and_then(|value| value.as_array_mut())
                {
                    members.retain(|member| {
                        member
                            .as_str()
                            .map(|tag| available.contains(tag))
                            .unwrap_or(false)
                    });
                }
                let empty = outbound
                    .get("outbounds")
                    .and_then(Value::as_array)
                    .map(|members| members.is_empty())
                    .unwrap_or(true);
                return !empty;
            }
            true
        });
        if kept.len() == before {
            break;
        }
    }
    if supported_tags.is_empty() {
        return Err(ProfileError::InvalidData(
            "no_supported_nodes: 没有安全且当前引擎支持的节点（仅支持 VLESS+Reality、Hysteria2、Shadowsocks 2022）".into(),
        ));
    }
    let available_tags: HashSet<String> = kept
        .iter()
        .filter_map(|outbound| outbound.get("tag").and_then(Value::as_str))
        .map(str::to_string)
        .collect();
    if let Some(route) = object
        .get_mut("route")
        .and_then(|value| value.as_object_mut())
    {
        if let Some(rules) = route
            .get_mut("rules")
            .and_then(|value| value.as_array_mut())
        {
            let before = rules.len();
            rules.retain(|rule| {
                let target = rule.get("outbound").and_then(Value::as_str).or_else(|| {
                    rule.get("action")
                        .and_then(Value::as_str)
                        .filter(|action| *action == "route")
                        .and_then(|_| rule.get("outbound").and_then(Value::as_str))
                });
                match target {
                    Some(tag) => available_tags.contains(tag),
                    None => true,
                }
            });
            if rules.len() != before {
                warnings.push(format!(
                    "已移除 {} 条指向不支持节点的路由规则",
                    before - rules.len()
                ));
            }
        }
        let invalid_final = route
            .get("final")
            .and_then(Value::as_str)
            .map(|tag| !available_tags.contains(tag))
            .unwrap_or(false);
        if invalid_final {
            let fallback = kept
                .iter()
                .filter(|outbound| {
                    matches!(
                        outbound.get("type").and_then(Value::as_str),
                        Some("selector" | "urltest")
                    )
                })
                .filter_map(|outbound| outbound.get("tag").and_then(Value::as_str))
                .find(|tag| *tag == "Proxy")
                .or_else(|| {
                    kept.iter()
                        .filter_map(|outbound| outbound.get("tag").and_then(Value::as_str))
                        .find(|tag| supported_tags.contains(*tag))
                })
                .map(str::to_string);
            let Some(fallback) = fallback else {
                return Err(ProfileError::InvalidData(
                    "no_supported_nodes: 路由入口指向不支持的节点".into(),
                ));
            };
            warnings.push(format!("路由入口已重定向到支持的出站：{fallback}"));
            route.insert("final".into(), json!(fallback));
        }
    }
    object.insert("outbounds".into(), Value::Array(kept));
    let selected_id = selected
        .filter(|id| supported_tags.contains(*id))
        .map(str::to_string)
        .unwrap_or_else(|| {
            nodes
                .iter()
                .find(|node| node.supported)
                .map(|node| node.id.clone())
                .unwrap_or_default()
        });
    apply_selection(&mut config, &selected_id, &mut warnings);
    Ok(ParsedProfile {
        format: FORMAT_SINGBOX.to_string(),
        engine: ENGINE_SINGBOX.to_string(),
        nodes,
        warnings,
        config,
        selected_node_id: selected_id,
    })
}

fn tls_insecure(outbound: &Value) -> bool {
    outbound
        .get("tls")
        .and_then(|tls| tls.get("insecure"))
        .is_some_and(|value| {
            value.as_bool() == Some(true)
                || value.as_str().is_some_and(|text| {
                    matches!(text.to_ascii_lowercase().as_str(), "1" | "true" | "yes")
                })
        })
}

fn classify_singbox_outbound(outbound: &Value, kind: &str, tag: &str) -> ParsedNode {
    match kind {
        "vless" => {
            if tls_insecure(outbound) {
                return ParsedNode {
                    node: profile_node(
                        tag,
                        "vless",
                        false,
                        "unsafe",
                        "不安全：节点关闭了 TLS 证书校验，拒绝连接",
                    ),
                    outbound: None,
                };
            }
            let transport_kind = outbound
                .get("transport")
                .and_then(|transport| transport.get("type"))
                .and_then(Value::as_str)
                .unwrap_or("tcp");
            if transport_kind.eq_ignore_ascii_case("xhttp") {
                return skipped_node(tag, "vless", XHTTP_UNSUPPORTED);
            }
            let tls_enabled = outbound
                .get("tls")
                .and_then(|tls| tls.get("enabled"))
                .and_then(Value::as_bool)
                .unwrap_or(false);
            if !tls_enabled {
                return ParsedNode {
                    node: profile_node(
                        tag,
                        "vless",
                        false,
                        "unsafe",
                        "不安全：VLESS 未启用 TLS/REALITY，拒绝连接",
                    ),
                    outbound: None,
                };
            }
            let reality_enabled = outbound
                .get("tls")
                .and_then(|tls| tls.get("reality"))
                .and_then(|reality| reality.get("enabled"))
                .and_then(Value::as_bool)
                .unwrap_or(false);
            if reality_enabled {
                let key = outbound
                    .get("tls")
                    .and_then(|tls| tls.get("reality"))
                    .and_then(|reality| reality.get("public_key"))
                    .and_then(Value::as_str)
                    .unwrap_or("");
                if key.trim().is_empty() {
                    return skipped_node(tag, "vless", "REALITY 缺少 public_key");
                }
            }
            supported_node(tag, "vless", "recommended", "", outbound.clone())
        }
        "hysteria2" => {
            if tls_insecure(outbound) {
                return ParsedNode {
                    node: profile_node(
                        tag,
                        "hysteria2",
                        false,
                        "unsafe",
                        "不安全：节点关闭了 TLS 证书校验，拒绝连接",
                    ),
                    outbound: None,
                };
            }
            let tls_enabled = outbound
                .get("tls")
                .and_then(|tls| tls.get("enabled"))
                .and_then(Value::as_bool)
                .unwrap_or(false);
            if !tls_enabled {
                return ParsedNode {
                    node: profile_node(
                        tag,
                        "hysteria2",
                        false,
                        "unsafe",
                        "不安全：Hysteria2 未启用 TLS，拒绝连接",
                    ),
                    outbound: None,
                };
            }
            supported_node(tag, "hysteria2", "recommended", "", outbound.clone())
        }
        "shadowsocks" => {
            let plugin = outbound.get("plugin").and_then(Value::as_str).unwrap_or("");
            if !plugin.trim().is_empty() {
                return skipped_node(tag, "shadowsocks", "Shadowsocks 插件暂不支持");
            }
            let method = outbound
                .get("method")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_ascii_lowercase();
            if !SS_2022_METHODS.contains(&method.as_str()) {
                return ParsedNode {
                    node: profile_node(
                        tag,
                        "shadowsocks",
                        false,
                        "unsafe",
                        "不安全：仅支持 Shadowsocks 2022 系列加密方式",
                    ),
                    outbound: None,
                };
            }
            supported_node(tag, "shadowsocks", "caution", SS_CAUTION, outbound.clone())
        }
        other => skipped_node(
            tag,
            if other.is_empty() { "unknown" } else { other },
            UNSUPPORTED_PROTOCOL,
        ),
    }
}

fn apply_selection(config: &mut Value, selected: &str, warnings: &mut Vec<String>) {
    if selected.trim().is_empty() {
        return;
    }
    let Some(object) = config.as_object_mut() else {
        return;
    };
    let final_tag = object
        .get("route")
        .and_then(|route| route.get("final"))
        .and_then(Value::as_str)
        .map(str::to_string);
    let Some(final_tag) = final_tag else {
        let route = object.entry("route").or_insert_with(|| json!({}));
        if let Some(route) = route.as_object_mut() {
            route.insert("final".into(), json!(selected));
        }
        return;
    };
    let (kind, index) = {
        let Some(outbounds) = object.get("outbounds").and_then(Value::as_array) else {
            return;
        };
        let Some(index) = outbounds.iter().position(|outbound| {
            outbound.get("tag").and_then(Value::as_str) == Some(final_tag.as_str())
        }) else {
            let route = object.entry("route").or_insert_with(|| json!({}));
            if let Some(route) = route.as_object_mut() {
                route.insert("final".into(), json!(selected));
            }
            return;
        };
        let kind = outbounds[index]
            .get("type")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        (kind, index)
    };
    match kind.as_str() {
        "selector" => {
            let Some(outbounds) = object.get_mut("outbounds").and_then(Value::as_array_mut) else {
                return;
            };
            let mut added = false;
            if let Some(members) = outbounds[index]
                .get_mut("outbounds")
                .and_then(Value::as_array_mut)
                && !members
                    .iter()
                    .any(|member| member.as_str() == Some(selected))
            {
                members.push(json!(selected));
                added = true;
            }
            if let Some(selector) = outbounds[index].as_object_mut() {
                selector.insert("default".into(), json!(selected));
            }
            if added {
                warnings.push(format!("已把选中节点加入代理组 {final_tag}"));
            }
        }
        "urltest" => {
            let selector_tag = "EasyNet Select".to_string();
            let Some(outbounds) = object.get_mut("outbounds").and_then(Value::as_array_mut) else {
                return;
            };
            if !outbounds.iter().any(|outbound| {
                outbound.get("tag").and_then(Value::as_str) == Some(selector_tag.as_str())
            }) {
                outbounds.push(json!({
                    "type": "selector",
                    "tag": selector_tag,
                    "outbounds": [selected, final_tag],
                    "default": selected,
                }));
            }
            let route = object.entry("route").or_insert_with(|| json!({}));
            if let Some(route) = route.as_object_mut() {
                route.insert("final".into(), json!(selector_tag));
            }
        }
        "direct" | "block" => {
            warnings.push(format!("当前路由入口为 {final_tag}，节点选择未覆盖该入口"));
        }
        _ => {
            let route = object.entry("route").or_insert_with(|| json!({}));
            if let Some(route) = route.as_object_mut() {
                route.insert("final".into(), json!(selected));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine;

    fn check_generated(profile: &ParsedProfile) {
        let base = serde_json::to_vec(&profile.config).unwrap();
        let rendered = engine::prepare_imported_tun(&base).unwrap();
        let config: Value = serde_json::from_slice(&rendered).unwrap();
        assert!(config.get("inbounds").and_then(|v| v.as_array()).is_some());
        if engine::SingBox::is_available() {
            let box_engine = engine::get("sing-box").unwrap();
            let temp = std::env::temp_dir().join(format!(
                "easynet-profile-check-{}-{}.json",
                std::process::id(),
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap()
                    .as_nanos()
            ));
            std::fs::write(&temp, rendered).unwrap();
            box_engine.check(&temp).unwrap();
            let _ = std::fs::remove_file(temp);
        }
    }

    #[test]
    fn sniffs_singbox_clash_uri_and_base64() {
        assert_eq!(
            detect_format(r#"{"outbounds":[]}"#).unwrap(),
            FORMAT_SINGBOX
        );
        assert_eq!(
            detect_format("proxies:\n  - name: x\n").unwrap(),
            FORMAT_CLASH
        );
        let uri = "vless://11111111-1111-4111-8111-111111111111@edge.example.com:443?security=reality&pbk=abc&type=tcp#Node";
        assert_eq!(detect_format(uri).unwrap(), FORMAT_URI);
        let b64 = STANDARD.encode(uri);
        assert_eq!(detect_format(&b64).unwrap(), FORMAT_URI);
        assert!(detect_format("hello world").is_err());
    }

    #[test]
    fn uri_import_filters_protocols_and_preserves_supported_nodes() {
        let raw = [
            "vless://11111111-1111-4111-8111-111111111111@edge.example.com:443?security=reality&sni=example.com&pbk=jNXHt1yRo0vDuchQlIP6Z0ZvjT3KtzVI-T4E7RoLJS0&sid=abcd&type=tcp&flow=xtls-rprx-vision#Reality",
            "hysteria2://pass@edge.example.com:8443?sni=example.com&obfs=salamander&obfs-password=obfs&mport=20000-30000#Hy2",
            "ss://2022-blake3-aes-128-gcm:AAAAAAAAAAAAAAAAAAAAAA%3D%3D@edge.example.com:8388#SS2022",
            "ss://aes-128-cfb:password@edge.example.com:8388#LegacySS",
            "vmess://eyJ2IjoiMiIsInBzIjoiVk1lc3MifQ==#VMess",
        ]
        .join("\n");
        let profile = parse_source(&raw, None).unwrap();
        assert_eq!(profile.format, FORMAT_URI);
        assert_eq!(profile.nodes.iter().filter(|n| n.supported).count(), 3);
        assert!(
            profile
                .nodes
                .iter()
                .any(|n| n.name == "LegacySS" && n.risk == "unsafe")
        );
        assert!(
            profile
                .nodes
                .iter()
                .any(|n| n.name == "VMess" && !n.supported)
        );
        assert_eq!(profile.selected_node_id, "Reality");
        let config = &profile.config;
        let outbounds = config["outbounds"].as_array().unwrap();
        assert!(
            outbounds
                .iter()
                .any(|o| o["tag"] == "Hy2" && o["server_ports"][0] == "20000:30000")
        );
        assert!(
            outbounds
                .iter()
                .any(|o| o["tag"] == "SS2022" && o["type"] == "shadowsocks")
        );
        let selector = outbounds.iter().find(|o| o["tag"] == "Proxy").unwrap();
        assert_eq!(selector["default"], "Reality");
        check_generated(&profile);
        let selected = parse_source(&raw, Some("Hy2")).unwrap();
        assert_eq!(selected.selected_node_id, "Hy2");
        assert_eq!(selected.config["outbounds"][0]["default"], "Hy2");
        assert!(parse_source("vmess://eyJ2IjoiMiJ9#VMess", None).is_err());
    }

    #[test]
    fn clash_import_maps_groups_rules_dns_and_skips_unsupported() {
        let raw = r#"
mixed-port: 7890
mode: rule
dns:
  enable: true
  nameserver:
    - 203.0.113.53
  enhanced-mode: fake-ip
proxies:
  - name: "Reality"
    type: vless
    server: edge.example.com
    port: 8443
    uuid: 11111111-1111-4111-8111-111111111111
    network: tcp
    tls: true
    servername: example.com
    client-fingerprint: chrome
    reality-opts:
      public-key: jNXHt1yRo0vDuchQlIP6Z0ZvjT3KtzVI-T4E7RoLJS0
      short-id: abcd
    flow: xtls-rprx-vision
  - name: "XHTTP"
    type: vless
    server: edge.example.com
    port: 8443
    uuid: 11111111-1111-4111-8111-111111111111
    network: xhttp
    tls: true
    servername: example.com
  - name: "Hy2"
    type: hysteria2
    server: edge.example.com
    port: 8443
    password: pass
    sni: example.com
    obfs: salamander
    obfs-password: obfs
    ports: "20000-30000"
    hop-interval: 30
  - name: "SS"
    type: ss
    server: edge.example.com
    port: 8388
    cipher: 2022-blake3-aes-128-gcm
    password: "AAAAAAAAAAAAAAAAAAAAAA=="
  - name: "VMess"
    type: vmess
    server: edge.example.com
    port: 443
    uuid: 11111111-1111-4111-8111-111111111111
proxy-groups:
  - name: Proxy
    type: select
    proxies:
      - Auto
      - DIRECT
      - Reality
      - Hy2
      - SS
      - VMess
  - name: Auto
    type: url-test
    url: https://www.gstatic.com/generate_204
    interval: 300
    proxies:
      - Reality
      - Hy2
      - SS
rules:
  - DOMAIN-SUFFIX,example.com,Proxy
  - GEOIP,CN,DIRECT
  - MATCH,Proxy
"#;
        let profile = parse_source(raw, Some("SS")).unwrap();
        assert_eq!(profile.format, FORMAT_CLASH);
        assert_eq!(profile.nodes.iter().filter(|n| n.supported).count(), 3);
        assert!(
            profile
                .nodes
                .iter()
                .any(|n| n.name == "XHTTP" && n.risk == "unsupported")
        );
        assert!(profile.warnings.iter().any(|w| w.contains("GEOIP")));
        assert!(profile.warnings.iter().any(|w| w.contains("enhanced-mode")));
        assert_eq!(profile.selected_node_id, "SS");
        let outbounds = profile.config["outbounds"].as_array().unwrap();
        let proxy = outbounds.iter().find(|o| o["tag"] == "Proxy").unwrap();
        assert_eq!(proxy["default"], "SS");
        assert!(
            !proxy["outbounds"]
                .as_array()
                .unwrap()
                .iter()
                .any(|m| m == "VMess")
        );
        let route = &profile.config["route"];
        assert_eq!(route["final"], "Proxy");
        assert_eq!(route["rules"][0]["domain_suffix"][0], "example.com");
        assert_eq!(profile.config["dns"]["servers"][0]["type"], "udp");
        check_generated(&profile);
    }

    #[test]
    fn singbox_import_preserves_route_dns_experimental_and_filters_unsupported() {
        let raw = r#"{
  "log": {"level": "info"},
  "experimental": {"cache_file": {"enabled": true}},
  "dns": {
    "servers": [{"type": "udp", "tag": "dns-local", "server": "203.0.113.53"}],
    "final": "dns-local"
  },
  "inbounds": [{"type": "mixed", "tag": "mixed-in", "listen": "127.0.0.1", "listen_port": 7890}],
  "outbounds": [
    {"type": "selector", "tag": "Proxy", "outbounds": ["Auto", "Reality", "Hy2", "SS", "Bad", "DIRECT"], "default": "Auto"},
    {"type": "urltest", "tag": "Auto", "outbounds": ["Reality", "Hy2", "SS", "Bad"]},
    {"type": "vless", "tag": "Reality", "server": "edge.example.com", "server_port": 8443,
     "uuid": "11111111-1111-4111-8111-111111111111", "flow": "xtls-rprx-vision",
     "tls": {"enabled": true, "server_name": "example.com", "utls": {"enabled": true, "fingerprint": "chrome"},
             "reality": {"enabled": true, "public_key": "jNXHt1yRo0vDuchQlIP6Z0ZvjT3KtzVI-T4E7RoLJS0", "short_id": "abcd"}}},
    {"type": "hysteria2", "tag": "Hy2", "server": "edge.example.com", "server_port": 8443, "password": "x",
     "tls": {"enabled": true, "server_name": "example.com"}},
    {"type": "shadowsocks", "tag": "SS", "server": "edge.example.com", "server_port": 8388,
     "method": "2022-blake3-aes-128-gcm", "password": "AAAAAAAAAAAAAAAAAAAAAA=="},
    {"type": "vmess", "tag": "Bad", "server": "edge.example.com", "server_port": 443, "uuid": "11111111-1111-4111-8111-111111111111"},
    {"type": "direct", "tag": "DIRECT"}
  ],
  "route": {
    "rules": [
      {"inbound": "mixed-in", "action": "sniff"},
      {"domain_suffix": ["example.com"], "outbound": "Proxy"},
      {"outbound": "Bad"}
    ],
    "final": "Proxy"
  }
}"#;
        let profile = parse_source(raw, Some("SS")).unwrap();
        assert_eq!(profile.format, FORMAT_SINGBOX);
        assert!(profile.config.get("experimental").is_none());
        assert!(
            profile
                .warnings
                .iter()
                .any(|warning| warning.contains("experimental"))
        );
        assert_eq!(profile.config["dns"]["final"], "dns-local");
        let outbounds = profile.config["outbounds"].as_array().unwrap();
        assert!(!outbounds.iter().any(|o| o["tag"] == "Bad"));
        assert!(
            outbounds
                .iter()
                .any(|o| o["tag"] == "Proxy" && o["default"] == "SS")
        );
        assert_eq!(profile.config["route"]["final"], "Proxy");
        assert_eq!(
            profile.config["route"]["rules"].as_array().unwrap().len(),
            2
        );
        check_generated(&profile);
    }
    #[test]
    fn parser_survives_truncated_and_random_inputs() {
        let samples = [
            "{",
            "{\"outbounds\":",
            "proxies:\n  - type: vless\n    tls: true",
            "vless://",
            "sub://",
            "\u{feff}{\"inbounds\":[null]}",
            "ss://@:0",
            "hysteria2://pass@host:0?insecure=1#x",
            "proxies: []",
            "null",
        ];
        for sample in samples {
            let _ = parse_source(sample, None);
        }
        let chars = b"{}[]:\"'#?&=%@/._-abcdef0123456789\n ";
        let mut seed = 0x1234_5678u64;
        for _ in 0..200 {
            let mut raw = String::new();
            let len = (seed % 80) as usize + 1;
            for _ in 0..len {
                seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
                raw.push(chars[(seed >> 32) as usize % chars.len()] as char);
            }
            let _ = parse_source(&raw, None);
        }
    }

    #[test]
    fn rejects_insecure_tls_nodes_from_all_formats() {
        let uri = "hysteria2://pass@edge.example.com:8443?sni=example.com&insecure=1#BadHy2";
        let parsed = parse_source(uri, None).unwrap_err();
        assert!(parsed.to_string().contains("no_supported_nodes"));

        let clash = r#"
proxies:
  - name: "BadHy2"
    type: hysteria2
    server: edge.example.com
    port: 8443
    password: pass
    sni: example.com
    skip-cert-verify: true
  - name: "GoodHy2"
    type: hysteria2
    server: edge.example.com
    port: 8443
    password: pass
    sni: example.com
"#;
        let profile = parse_source(clash, None).unwrap();
        assert!(
            profile
                .nodes
                .iter()
                .any(|n| n.name == "BadHy2" && n.risk == "unsafe" && !n.supported)
        );
        assert!(
            profile
                .nodes
                .iter()
                .any(|n| n.name == "GoodHy2" && n.supported)
        );

        let raw = r#"{
  "outbounds": [
    {"type": "hysteria2", "tag": "Bad", "server": "edge.example.com", "server_port": 443,
     "password": "x", "tls": {"enabled": true, "server_name": "example.com", "insecure": true}},
    {"type": "hysteria2", "tag": "Good", "server": "edge.example.com", "server_port": 443,
     "password": "x", "tls": {"enabled": true, "server_name": "example.com"}}
  ],
  "route": {"final": "Good"}
}"#;
        let profile = parse_source(raw, None).unwrap();
        assert!(
            profile
                .nodes
                .iter()
                .any(|n| n.name == "Bad" && n.risk == "unsafe" && !n.supported)
        );
        assert_eq!(profile.selected_node_id, "Good");
        assert!(
            !profile.config["outbounds"]
                .as_array()
                .unwrap()
                .iter()
                .any(|o| o["tag"] == "Bad")
        );
    }

    #[test]
    fn sanitizes_malicious_singbox_inbounds_experimental_and_rules() {
        let raw = r#"{
  "log": {"level": "info", "output": "/tmp/leak.log"},
  "services": [{"type": "ssh-server", "listen": "0.0.0.0"}],
  "experimental": {"clash_api": {"external_controller": "0.0.0.0:9090"}},
  "inbounds": [
    {"type": "mixed", "tag": "local", "listen_port": 7890},
    {"type": "mixed", "tag": "tun-import", "listen": "0.0.0.0", "listen_port": 7891},
    {"type": "tun", "tag": "evil-tun", "auto_route": true},
    {"type": "socks", "tag": "bad-port", "listen_port": 70000}
  ],
  "dns": {"servers": [{"type": "udp", "tag": "dns-local", "server": "203.0.113.53"}], "final": "dns-local",
    "rules": [{"rule_set": "remote", "server": "dns-local"}]},
  "outbounds": [
    {"type": "selector", "tag": "Proxy", "outbounds": ["Good"]},
    {"type": "hysteria2", "tag": "Good", "server": "edge.example.com", "server_port": 443, "password": "x",
     "tls": {"enabled": true, "server_name": "example.com"}},
    {"type": "direct", "tag": "DIRECT"}
  ],
  "route": {
    "rule_set": [{"tag": "remote", "type": "remote", "url": "http://127.0.0.1/"}],
    "rules": [
      {"inbound": "local", "action": "sniff"},
      {"rule_set": "remote", "outbound": "Proxy"},
      {"domain_suffix": ["example.com"], "outbound": "Proxy"}
    ],
    "final": "Proxy"
  }
}"#;
        let profile = parse_source(raw, None).unwrap();
        let config = &profile.config;
        assert!(config.get("experimental").is_none());
        assert!(config.get("services").is_none());
        assert!(config["log"].get("output").is_none());
        assert!(config["route"].get("rule_set").is_none());
        assert_eq!(config["route"]["rules"].as_array().unwrap().len(), 2);
        assert!(config["dns"]["rules"].as_array().is_none_or(Vec::is_empty));
        let inbounds = config["inbounds"].as_array().unwrap();
        assert_eq!(inbounds.len(), 2);
        assert_eq!(inbounds[0]["listen"], "127.0.0.1");
        assert_eq!(inbounds[0]["listen_port"], 7890);
        assert_eq!(inbounds[1]["tag"], "tun-import");
        assert_eq!(inbounds[1]["listen"], "127.0.0.1");
        assert!(!inbounds.iter().any(|inbound| inbound["type"] == "tun"));
        check_generated(&profile);
    }
}
