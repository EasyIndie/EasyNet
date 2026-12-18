//! DNS automation (Cloudflare first) for pointing a hostname at a BYOC VPS.
//!
//! Token + zone mapping live in `<state>/dns/cloudflare.json` (mode 600).
//! Operations target exact hostnames only and keep records DNS-only.

use std::fmt;
use std::fs;
use std::net::Ipv4Addr;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::cloud::http::{Http, NativeHttp};
use crate::state::{self, Dirs, StateError};

const CF_BASE: &str = "https://api.cloudflare.com/client/v4";
const CONFIG_FILE: &str = "cloudflare.json";

fn cf_base() -> String {
    std::env::var("EASYNET_CLOUDFLARE_API_BASE").unwrap_or_else(|_| CF_BASE.to_string())
}

#[derive(Debug)]
pub struct DnsError(pub String);

impl fmt::Display for DnsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for DnsError {}

impl From<StateError> for DnsError {
    fn from(error: StateError) -> Self {
        Self(error.to_string())
    }
}

impl From<crate::cloud::CloudError> for DnsError {
    fn from(error: crate::cloud::CloudError) -> Self {
        Self(error.to_string())
    }
}

fn message(text: impl Into<String>) -> DnsError {
    DnsError(text.into())
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ZoneConfig {
    pub domain: String,
    pub zone_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct StoredConfig {
    version: u32,
    token: String,
    zones: Vec<ZoneConfig>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DnsStatus {
    pub configured: bool,
    pub provider: String,
    pub zones: Vec<ZoneConfig>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct DnsRecord {
    pub id: String,
    #[serde(rename = "type")]
    pub rtype: String,
    pub name: String,
    pub content: String,
    pub proxied: bool,
    pub ttl: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DnsApplyResult {
    pub host: String,
    pub ip: String,
    pub action: String,
    pub removed_aaaa: usize,
    pub proxied: bool,
}

fn config_path(dirs: &Dirs) -> PathBuf {
    dirs.root.join("dns").join(CONFIG_FILE)
}

fn load_config(dirs: &Dirs) -> Result<Option<StoredConfig>, DnsError> {
    let path = config_path(dirs);
    if !path.is_file() {
        return Ok(None);
    }
    let data = fs::read(&path).map_err(|e| message(e.to_string()))?;
    let config: StoredConfig =
        serde_json::from_slice(&data).map_err(|e| message(format!("invalid DNS config: {e}")))?;
    if config.version != 1 {
        return Err(message("unsupported DNS config version"));
    }
    Ok(Some(config))
}

fn save_config(dirs: &Dirs, config: &StoredConfig) -> Result<(), DnsError> {
    dirs.ensure_root()?;
    let data = serde_json::to_vec_pretty(config).map_err(|e| message(e.to_string()))?;
    state::write_private(&config_path(dirs), &data)?;
    Ok(())
}

fn valid_ipv4(text: &str) -> Result<String, DnsError> {
    let ip: Ipv4Addr = text
        .trim()
        .parse()
        .map_err(|_| message("DNS auto-update currently supports IPv4 addresses only"))?;
    Ok(ip.to_string())
}

fn valid_host(host: &str) -> bool {
    let host = host.trim();
    if host.is_empty() || host.len() > 253 || host.ends_with('.') {
        return false;
    }
    let labels: Vec<&str> = host.split('.').collect();
    if labels.len() < 2 {
        return false;
    }
    labels.iter().all(|label| {
        !label.is_empty()
            && label.len() <= 63
            && label
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-')
            && !label.starts_with('-')
            && !label.ends_with('-')
    })
}

fn valid_zone_domain(domain: &str) -> bool {
    valid_host(domain) && !domain.contains(' ')
}

fn cf_request(
    http: &NativeHttp,
    method: &str,
    path: &str,
    body: Option<&Value>,
) -> Result<Value, DnsError> {
    let response = http.request(method, path, body)?;
    if response.get("success").and_then(Value::as_bool) != Some(true) {
        let mut details = Vec::new();
        if let Some(errors) = response.get("errors").and_then(Value::as_array) {
            for error in errors {
                let code = error.get("code").and_then(Value::as_i64).unwrap_or(0);
                let text = error.get("message").and_then(Value::as_str).unwrap_or("");
                details.push(format!("{code}: {text}"));
            }
        }
        return Err(message(format!(
            "Cloudflare API error: {}",
            if details.is_empty() {
                "request failed".to_string()
            } else {
                details.join("; ")
            }
        )));
    }
    Ok(response.get("result").cloned().unwrap_or(Value::Null))
}

fn parse_zone_id(domain: &str, token: &str) -> Result<String, DnsError> {
    let http = NativeHttp::new(token.to_string(), cf_base());
    let query = format!("/zones?name={}", domain.replace(' ', "%20"));
    let result = cf_request(&http, "GET", &query, None)?;
    let zones = result.as_array().cloned().unwrap_or_default();
    let found = zones
        .iter()
        .find(|zone| zone.get("name").and_then(Value::as_str) == Some(domain));
    let Some(zone) = found else {
        return Err(message(format!(
            "Cloudflare zone {domain:?} not found (token needs Zone:Read, or pass --zone-id)"
        )));
    };
    zone.get("id")
        .and_then(Value::as_str)
        .map(str::to_string)
        .filter(|id| !id.is_empty())
        .ok_or_else(|| message("Cloudflare returned a zone without id"))
}

/// Stores/updates a Cloudflare token and zone mapping. The token is never
/// returned by status/records/set calls.
pub fn auth_cloudflare(
    dirs: &Dirs,
    domain: &str,
    token: &str,
    zone_id: Option<&str>,
) -> Result<DnsStatus, DnsError> {
    let domain = domain.trim().to_ascii_lowercase();
    if !valid_zone_domain(&domain) {
        return Err(message(format!("invalid zone domain: {domain:?}")));
    }
    let token = token.trim();
    if token.is_empty() || token.chars().any(char::is_whitespace) {
        return Err(message(
            "Cloudflare API token must be a non-empty single line",
        ));
    }
    let zone_id = match zone_id.map(str::trim).filter(|value| !value.is_empty()) {
        Some(id) => id.to_string(),
        None => parse_zone_id(&domain, token)?,
    };
    let mut config = load_config(dirs)?.unwrap_or(StoredConfig {
        version: 1,
        token: token.to_string(),
        zones: Vec::new(),
    });
    config.token = token.to_string();
    config.zones.retain(|zone| zone.domain != domain);
    config.zones.push(ZoneConfig { domain, zone_id });
    config.zones.sort_by(|a, b| a.domain.cmp(&b.domain));
    save_config(dirs, &config)?;
    Ok(DnsStatus {
        configured: true,
        provider: "cloudflare".into(),
        zones: config.zones,
    })
}

pub fn status(dirs: &Dirs) -> Result<DnsStatus, DnsError> {
    match load_config(dirs)? {
        Some(config) => Ok(DnsStatus {
            configured: true,
            provider: "cloudflare".into(),
            zones: config.zones,
        }),
        None => Ok(DnsStatus {
            configured: false,
            provider: "cloudflare".into(),
            zones: Vec::new(),
        }),
    }
}

fn find_zone<'a>(config: &'a StoredConfig, host: &str) -> Option<&'a ZoneConfig> {
    config
        .zones
        .iter()
        .filter(|zone| host == zone.domain || host.ends_with(&format!(".{}", zone.domain)))
        .max_by_key(|zone| zone.domain.len())
}

fn parse_records(result: &Value, host: &str) -> Vec<DnsRecord> {
    let mut records = Vec::new();
    for entry in result.as_array().into_iter().flatten() {
        let name = entry
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or_default();
        if name != host {
            continue;
        }
        let Ok(record) = serde_json::from_value::<DnsRecord>(entry.clone()) else {
            continue;
        };
        records.push(record);
    }
    records
}

fn cf_http(dirs: &Dirs, host: &str) -> Result<(NativeHttp, ZoneConfig), DnsError> {
    let Some(config) = load_config(dirs)? else {
        return Err(message(
            "Cloudflare DNS is not configured; run `dns auth cloudflare` first",
        ));
    };
    let host = host.trim().to_ascii_lowercase();
    if !valid_host(&host) {
        return Err(message(format!("invalid hostname: {host:?}")));
    }
    let zone = find_zone(&config, &host)
        .cloned()
        .ok_or_else(|| message(format!("hostname {host:?} is not under a configured zone")))?;
    Ok((NativeHttp::new(config.token, cf_base()), zone))
}

pub fn records(dirs: &Dirs, host: &str) -> Result<Vec<DnsRecord>, DnsError> {
    let host = host.trim().to_ascii_lowercase();
    let (http, zone) = cf_http(dirs, &host)?;
    let result = cf_request(
        &http,
        "GET",
        &format!(
            "/zones/{}/dns_records?name={}&per_page=100",
            zone.zone_id, host
        ),
        None,
    )?;
    Ok(parse_records(&result, &host))
}

/// Sets A record `host -> ip`, keeps DNS-only, and removes conflicting AAAA
/// records for the exact host. Requires explicit confirmation.
pub fn set_a(
    dirs: &Dirs,
    host: &str,
    ip: &str,
    confirmed: bool,
) -> Result<DnsApplyResult, DnsError> {
    if !confirmed {
        return Err(message("confirmation required before changing DNS records"));
    }
    let host = host.trim().to_ascii_lowercase();
    let ip = valid_ipv4(ip)?;
    let (http, zone) = cf_http(dirs, &host)?;
    let existing = records(dirs, &host)?;
    if existing.iter().any(|record| record.rtype == "CNAME") {
        return Err(message(format!(
            "a CNAME record exists for {host}; refusing to replace it automatically"
        )));
    }
    let payload = json!({
        "type": "A",
        "name": host,
        "content": ip,
        "proxied": false,
        "ttl": 120,
    });
    let mut a_records: Vec<DnsRecord> = existing
        .iter()
        .filter(|record| record.rtype == "A")
        .cloned()
        .collect();
    let mut removed_aaaa = 0usize;
    for record in existing.iter().filter(|record| record.rtype == "AAAA") {
        cf_request(
            &http,
            "DELETE",
            &format!("/zones/{}/dns_records/{}", zone.zone_id, record.id),
            None,
        )?;
        removed_aaaa += 1;
    }
    let action = if let Some(primary) = a_records.first() {
        // Remove extra A records for this exact host, keeping one canonical row.
        for extra in a_records.iter().skip(1) {
            cf_request(
                &http,
                "DELETE",
                &format!("/zones/{}/dns_records/{}", zone.zone_id, extra.id),
                None,
            )?;
        }
        if primary.content == ip && !primary.proxied {
            "unchanged".to_string()
        } else {
            cf_request(
                &http,
                "PATCH",
                &format!("/zones/{}/dns_records/{}", zone.zone_id, primary.id),
                Some(&payload),
            )?;
            "updated".to_string()
        }
    } else {
        cf_request(
            &http,
            "POST",
            &format!("/zones/{}/dns_records", zone.zone_id),
            Some(&payload),
        )?;
        "created".to_string()
    };
    a_records.clear();
    // Verify the resulting exact record.
    let after = records(dirs, &host)?;
    let matches = after
        .iter()
        .any(|record| record.rtype == "A" && record.content == ip && !record.proxied);
    if !matches {
        return Err(message(format!(
            "Cloudflare did not confirm A {host} -> {ip}"
        )));
    }
    Ok(DnsApplyResult {
        host,
        ip,
        action,
        removed_aaaa,
        proxied: false,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_ipv4_and_hosts() {
        assert_eq!(valid_ipv4("203.0.113.10").unwrap(), "203.0.113.10");
        assert!(valid_ipv4("2001:db8::1").is_err());
        assert!(valid_ipv4("not-an-ip").is_err());
        assert!(valid_host("test-world.example.com"));
        assert!(!valid_host("bad_host.example.com"));
        assert!(!valid_host("-bad.example.com"));
    }

    #[test]
    fn selects_longest_matching_zone() {
        let config = StoredConfig {
            version: 1,
            token: "x".into(),
            zones: vec![
                ZoneConfig {
                    domain: "example.com".into(),
                    zone_id: "z1".into(),
                },
                ZoneConfig {
                    domain: "sub.example.com".into(),
                    zone_id: "z2".into(),
                },
            ],
        };
        assert_eq!(
            find_zone(&config, "host.sub.example.com").unwrap().zone_id,
            "z2"
        );
        assert_eq!(
            find_zone(&config, "test-world.example.com")
                .unwrap()
                .zone_id,
            "z1"
        );
        assert!(find_zone(&config, "example.org").is_none());
    }
}
