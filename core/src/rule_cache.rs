//! Local prefetch/cache for server-published sing-box rule sets.
//!
//! Self-hosted `/singbox` subscriptions reference remote `.srs` rule sets.
//! Mobile/desktop clients download them before starting libbox, verify them
//! against the server `manifest.json`, reuse unchanged cached files, and fall
//! back to the last known copy (or to a no-split config) when the network is
//! unavailable. The prepared config uses a placeholder directory that the
//! platform VPN extension replaces after materializing the cached files in its
//! own container.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use url::Url;

use crate::state;

pub const RULE_DIR_PLACEHOLDER: &str = "__EASYNET_RULES_DIR__";
const MAX_RULE_SET_BYTES: u64 = 4 * 1024 * 1024;
const MAX_MANIFEST_BYTES: u64 = 256 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreparedRuleSets {
    pub config: Vec<u8>,
    /// tag -> base64(.srs)
    pub rule_sets: BTreeMap<String, String>,
    pub warnings: Vec<String>,
}

fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    digest
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect::<String>()
}

fn valid_tag(tag: &str) -> bool {
    !tag.is_empty()
        && tag.len() <= 64
        && tag
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_')
}

fn cache_path(cache_dir: &Path, tag: &str) -> PathBuf {
    cache_dir.join(format!("{tag}.srs"))
}

fn manifest_url(rule_url: &str) -> Option<String> {
    let mut url = Url::parse(rule_url).ok()?;
    let path = url.path().to_string();
    let slash = path.rfind('/')?;
    url.set_path(&format!("{}manifest.json", &path[..=slash]));
    url.set_query(None);
    url.set_fragment(None);
    Some(url.to_string())
}

fn parse_manifest(bytes: &[u8]) -> Result<HashMap<String, String>, String> {
    let value: Value = serde_json::from_slice(bytes).map_err(|error| error.to_string())?;
    let mut result = HashMap::new();
    if let Some(files) = value.get("files").and_then(Value::as_array) {
        for item in files {
            let Some(tag) = item.get("tag").and_then(Value::as_str) else {
                continue;
            };
            let Some(sha) = item.get("sha256").and_then(Value::as_str) else {
                continue;
            };
            if valid_tag(tag) && sha.len() == 64 && sha.bytes().all(|b| b.is_ascii_hexdigit()) {
                result.insert(tag.to_string(), sha.to_ascii_lowercase());
            }
        }
    }
    Ok(result)
}

fn read_cached(cache_dir: &Path, tag: &str) -> Option<Vec<u8>> {
    if !valid_tag(tag) {
        return None;
    }
    let bytes = fs::read(cache_path(cache_dir, tag)).ok()?;
    if bytes.is_empty() || bytes.len() as u64 > MAX_RULE_SET_BYTES {
        return None;
    }
    Some(bytes)
}

fn write_cached(cache_dir: &Path, tag: &str, bytes: &[u8]) -> Result<(), String> {
    if !valid_tag(tag) {
        return Err("invalid rule-set tag".into());
    }
    state::write_private(&cache_path(cache_dir, tag), bytes)
        .map_err(|error| format!("write rule-set cache: {error}"))
}

fn filter_rule_set_references(rules: &mut Vec<Value>, retained: &HashSet<String>) {
    rules.retain_mut(|rule| {
        let Some(object) = rule.as_object_mut() else {
            return false;
        };
        let Some(reference) = object.get_mut("rule_set") else {
            return true;
        };
        match reference {
            Value::String(tag) => retained.contains(tag),
            Value::Array(items) => {
                items.retain(|item| item.as_str().is_some_and(|tag| retained.contains(tag)));
                !items.is_empty()
            }
            _ => true,
        }
    });
}

fn rewrite_config(
    config: &mut Value,
    retained: &BTreeMap<String, (String, Vec<u8>)>,
) -> Result<(), String> {
    let ids: HashSet<String> = retained.keys().cloned().collect();
    let object = config
        .as_object_mut()
        .ok_or_else(|| "sing-box config top-level must be an object".to_string())?;
    let Some(route) = object.get_mut("route").and_then(Value::as_object_mut) else {
        return Ok(());
    };
    if let Some(entries) = route.get_mut("rule_set").and_then(Value::as_array_mut) {
        entries.retain(|entry| {
            entry
                .get("type")
                .and_then(Value::as_str)
                .map(|kind| kind != "remote")
                .unwrap_or(false)
        });
        for (tag, (format, _)) in retained {
            entries.push(json!({
                "type": "local",
                "tag": tag,
                "format": format,
                "path": format!("{RULE_DIR_PLACEHOLDER}/{tag}.srs"),
            }));
        }
        if entries.is_empty() {
            route.remove("rule_set");
        }
    }
    if let Some(rules) = route.get_mut("rules").and_then(Value::as_array_mut) {
        filter_rule_set_references(rules, &ids);
    }
    route.remove("default_http_client");
    object.remove("http_clients");
    if let Some(dns) = object.get_mut("dns").and_then(Value::as_object_mut)
        && let Some(rules) = dns.get_mut("rules").and_then(Value::as_array_mut)
    {
        filter_rule_set_references(rules, &ids);
    }
    Ok(())
}

/// Prepares rule sets with an injected HTTP fetcher. `fetch` receives an
/// absolute URL and returns the response bytes (or a human-readable error).
pub fn prepare_with_fetcher<F>(
    config: &[u8],
    cache_dir: &Path,
    fetch: F,
) -> Result<PreparedRuleSets, String>
where
    F: Fn(&str) -> Result<Vec<u8>, String>,
{
    let mut value: Value =
        serde_json::from_slice(config).map_err(|error| format!("invalid config: {error}"))?;
    let remote: Vec<(String, String, String)> = value
        .get("route")
        .and_then(|route| route.get("rule_set"))
        .and_then(Value::as_array)
        .map(|entries| {
            entries
                .iter()
                .filter_map(|entry| {
                    if entry.get("type").and_then(Value::as_str) != Some("remote") {
                        return None;
                    }
                    let tag = entry.get("tag").and_then(Value::as_str)?.trim();
                    let url = entry.get("url").and_then(Value::as_str)?.trim();
                    if tag.is_empty() || url.is_empty() {
                        return None;
                    }
                    let format = entry
                        .get("format")
                        .and_then(Value::as_str)
                        .unwrap_or("binary")
                        .to_string();
                    Some((tag.to_string(), url.to_string(), format))
                })
                .collect()
        })
        .unwrap_or_default();
    if remote.is_empty() {
        return Ok(PreparedRuleSets {
            config: config.to_vec(),
            rule_sets: BTreeMap::new(),
            warnings: Vec::new(),
        });
    }
    let mut warnings = Vec::new();
    let mut manifest: Option<HashMap<String, String>> = None;
    if let Some(manifest_url) = remote.first().and_then(|(_, url, _)| manifest_url(url)) {
        match fetch(&manifest_url).and_then(|bytes| {
            if bytes.len() as u64 > MAX_MANIFEST_BYTES {
                return Err("manifest too large".into());
            }
            parse_manifest(&bytes)
        }) {
            Ok(entries) => manifest = Some(entries),
            Err(error) => warnings.push(format!("规则集清单获取失败：{error}")),
        }
    }
    let mut retained: BTreeMap<String, (String, Vec<u8>)> = BTreeMap::new();
    let mut encoded: BTreeMap<String, String> = BTreeMap::new();
    for (tag, url, format) in remote {
        if !valid_tag(&tag) {
            warnings.push(format!("已跳过非法规则集 tag：{tag}"));
            continue;
        }
        let cached = read_cached(cache_dir, &tag);
        let expected = manifest.as_ref().and_then(|entries| entries.get(&tag));
        let selected = if let Some(expected) = expected {
            if let Some(bytes) = cached.as_ref()
                && sha256_hex(bytes) == *expected
            {
                Some(bytes.clone())
            } else {
                match fetch(&url) {
                    Ok(bytes)
                        if !bytes.is_empty()
                            && bytes.len() as u64 <= MAX_RULE_SET_BYTES
                            && sha256_hex(&bytes) == *expected =>
                    {
                        if let Err(error) = write_cached(cache_dir, &tag, &bytes) {
                            warnings.push(format!("规则集 {tag} 缓存失败：{error}"));
                        }
                        Some(bytes)
                    }
                    Ok(_) => {
                        warnings.push(format!("规则集 {tag} 校验失败"));
                        cached
                    }
                    Err(error) => {
                        warnings.push(format!("规则集 {tag} 更新失败：{error}"));
                        cached
                    }
                }
            }
        } else if let Some(bytes) = cached {
            Some(bytes)
        } else {
            match fetch(&url) {
                Ok(bytes) if !bytes.is_empty() && bytes.len() as u64 <= MAX_RULE_SET_BYTES => {
                    if let Err(error) = write_cached(cache_dir, &tag, &bytes) {
                        warnings.push(format!("规则集 {tag} 缓存失败：{error}"));
                    }
                    Some(bytes)
                }
                Ok(_) => {
                    warnings.push(format!("规则集 {tag} 内容无效"));
                    None
                }
                Err(error) => {
                    warnings.push(format!("规则集 {tag} 下载失败：{error}"));
                    None
                }
            }
        };
        if let Some(bytes) = selected {
            encoded.insert(tag.clone(), BASE64.encode(&bytes));
            retained.insert(tag, (format, bytes));
        } else {
            warnings.push(format!("规则集 {tag} 不可用，已回退为不使用该规则集"));
        }
    }
    rewrite_config(&mut value, &retained)?;
    let config = serde_json::to_vec_pretty(&value).map_err(|error| error.to_string())?;
    Ok(PreparedRuleSets {
        config,
        rule_sets: encoded,
        warnings,
    })
}

fn http_get(url: &str) -> Result<Vec<u8>, String> {
    let parsed = Url::parse(url).map_err(|error| error.to_string())?;
    if parsed.scheme() != "https" {
        return Err("规则集链接必须使用 HTTPS".into());
    }
    let connector =
        native_tls::TlsConnector::new().map_err(|error| format!("无法初始化 TLS：{error}"))?;
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(5))
        .timeout(Duration::from_secs(15))
        .redirects(2)
        .tls_connector(Arc::new(connector))
        .build();
    let response = agent
        .get(url)
        .set("User-Agent", "EasyNet/0.10")
        .call()
        .map_err(|error| match error {
            ureq::Error::Status(status, _) => format!("HTTP {status}"),
            ureq::Error::Transport(error) => error.to_string(),
        })?;
    let mut bytes = Vec::new();
    response
        .into_reader()
        .take(MAX_RULE_SET_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| error.to_string())?;
    if bytes.len() as u64 > MAX_RULE_SET_BYTES {
        return Err("规则集文件过大".into());
    }
    Ok(bytes)
}

pub fn prepare_for_runtime(config: &[u8], cache_dir: &Path) -> Result<PreparedRuleSets, String> {
    prepare_with_fetcher(config, cache_dir, http_get)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    fn sample_config() -> Vec<u8> {
        json!({
            "inbounds": [{"type": "tun", "tag": "tun-in"}],
            "outbounds": [{"type": "direct", "tag": "DIRECT"}],
            "route": {
                "rules": [
                    {"inbound": "tun-in", "action": "sniff"},
                    {"rule_set": ["cn-domains"], "action": "route", "outbound": "DIRECT"},
                    {"rule_set": "ads", "action": "reject"}
                ],
                "rule_set": [
                    {"type": "remote", "tag": "cn-domains", "format": "binary", "url": "https://edge.example.com/s/token/rules/cn-domains.srs"},
                    {"type": "remote", "tag": "cn-ips", "format": "binary", "url": "https://edge.example.com/s/token/rules/cn-ips.srs"},
                    {"type": "remote", "tag": "ads", "format": "binary", "url": "https://edge.example.com/s/token/rules/ads.srs"}
                ],
                "default_http_client": "ruleset",
                "final": "Proxy"
            },
            "dns": {
                "servers": [{"type": "local", "tag": "local"}],
                "rules": [{"rule_set": "cn-domains", "action": "route", "server": "local"}],
                "final": "local"
            },
            "http_clients": [{"tag": "ruleset", "detour": "DIRECT"}]
        })
        .to_string()
        .into_bytes()
    }

    fn manifest(entries: &[(&str, &[u8])]) -> Vec<u8> {
        let files: Vec<Value> = entries
            .iter()
            .map(|(tag, bytes)| json!({"tag": tag, "sha256": sha256_hex(bytes)}))
            .collect();
        serde_json::to_vec(&json!({"files": files})).unwrap()
    }

    #[test]
    fn prefetches_cache_rewrites_local_paths_and_skips_unchanged_downloads() {
        let root = std::env::temp_dir().join(format!("easynet-rule-cache-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let cache = root.join("rules");
        let cn = b"cn-bytes".to_vec();
        let ips = b"ips-bytes".to_vec();
        let ads = b"ads-bytes".to_vec();
        let manifest = manifest(&[("cn-domains", &cn), ("cn-ips", &ips), ("ads", &ads)]);
        let fetches = RefCell::new(Vec::<String>::new());
        let fetch = |url: &str| -> Result<Vec<u8>, String> {
            fetches.borrow_mut().push(url.to_string());
            if url.ends_with("manifest.json") {
                Ok(manifest.clone())
            } else if url.ends_with("cn-domains.srs") {
                Ok(cn.clone())
            } else if url.ends_with("cn-ips.srs") {
                Ok(ips.clone())
            } else if url.ends_with("ads.srs") {
                Ok(ads.clone())
            } else {
                Err("unexpected".into())
            }
        };
        let prepared = prepare_with_fetcher(&sample_config(), &cache, fetch).unwrap();
        assert_eq!(prepared.rule_sets.len(), 3);
        assert_eq!(
            BASE64
                .decode(prepared.rule_sets.get("cn-domains").unwrap())
                .unwrap(),
            cn
        );
        let rewritten: Value = serde_json::from_slice(&prepared.config).unwrap();
        assert!(rewritten.get("http_clients").is_none());
        assert!(rewritten["route"].get("default_http_client").is_none());
        let entries = rewritten["route"]["rule_set"].as_array().unwrap();
        assert_eq!(entries.len(), 3);
        assert!(entries.iter().all(|entry| entry["type"] == "local"));
        let cn_entry = entries
            .iter()
            .find(|entry| entry["tag"] == "cn-domains")
            .unwrap();
        assert_eq!(cn_entry["path"], "__EASYNET_RULES_DIR__/cn-domains.srs");
        assert_eq!(fetches.borrow().len(), 4);

        let second_fetches = RefCell::new(0usize);
        let second = prepare_with_fetcher(&sample_config(), &cache, |url: &str| {
            *second_fetches.borrow_mut() += 1;
            if url.ends_with("manifest.json") {
                Ok(manifest.clone())
            } else {
                panic!("cached rule set should not be re-downloaded: {url}");
            }
        })
        .unwrap();
        assert_eq!(second.rule_sets.len(), 3);
        assert_eq!(*second_fetches.borrow(), 1);
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn falls_back_to_cached_rule_set_when_update_fails() {
        let root =
            std::env::temp_dir().join(format!("easynet-rule-fallback-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let cache = root.join("rules");
        let old = b"old-rule-set".to_vec();
        let new = b"new-rule-set".to_vec();
        let manifest_old = manifest(&[("cn-domains", &old)]);
        let config = json!({
            "route": {
                "rules": [{"rule_set": ["cn-domains"], "outbound": "DIRECT"}],
                "rule_set": [{"type": "remote", "tag": "cn-domains", "url": "https://edge.example.com/s/token/rules/cn-domains.srs"}],
                "default_http_client": "ruleset"
            },
            "http_clients": [{"tag": "ruleset", "detour": "DIRECT"}]
        })
        .to_string()
        .into_bytes();
        prepare_with_fetcher(&config, &cache, |url: &str| {
            if url.ends_with("manifest.json") {
                Ok(manifest_old.clone())
            } else {
                Ok(old.clone())
            }
        })
        .unwrap();
        let manifest_new = manifest(&[("cn-domains", &new)]);
        let warned = prepare_with_fetcher(&config, &cache, |url: &str| {
            if url.ends_with("manifest.json") {
                Ok(manifest_new.clone())
            } else {
                Err("offline".into())
            }
        })
        .unwrap();
        let bytes = BASE64
            .decode(warned.rule_sets.get("cn-domains").unwrap())
            .unwrap();
        assert_eq!(bytes, old);
        assert!(
            warned
                .warnings
                .iter()
                .any(|message| message.contains("更新失败"))
        );
        let rewritten: Value = serde_json::from_slice(&warned.config).unwrap();
        assert_eq!(rewritten["route"]["rule_set"][0]["type"], "local");
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn missing_cache_and_network_drops_rule_sets_and_dependent_rules() {
        let root =
            std::env::temp_dir().join(format!("easynet-rule-missing-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let cache = root.join("rules");
        let prepared =
            prepare_with_fetcher(&sample_config(), &cache, |_url: &str| Err("offline".into()))
                .unwrap();
        assert!(prepared.rule_sets.is_empty());
        let rewritten: Value = serde_json::from_slice(&prepared.config).unwrap();
        assert!(rewritten.get("http_clients").is_none());
        assert!(rewritten["route"].get("rule_set").is_none());
        assert!(rewritten["route"].get("default_http_client").is_none());
        let route_rules = rewritten["route"]["rules"].as_array().unwrap();
        assert!(
            route_rules
                .iter()
                .all(|rule| rule.get("rule_set").is_none())
        );
        assert_eq!(route_rules.len(), 1);
        let dns_rules = rewritten["dns"]["rules"].as_array().unwrap();
        assert!(dns_rules.is_empty());
    }
}
