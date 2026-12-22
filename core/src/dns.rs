//! DNS automation (Cloudflare first) for pointing a hostname at a BYOC VPS.
//!
//! Token + zone mapping live in `<state>/dns/cloudflare.json` (mode 600).
//! Operations target exact hostnames only and keep records DNS-only.

use std::fmt;
use std::fs;
use std::net::Ipv4Addr;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use base64::Engine as _;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use url::Url;

use crate::cloud::http::{Http, NativeHttp};
use crate::state::{self, Dirs, StateError};

const CF_BASE: &str = "https://api.cloudflare.com/client/v4";
const CF_OAUTH_TOKEN_URL: &str = "https://dash.cloudflare.com/oauth2/token";
pub const CLOUDFLARE_OAUTH_CLIENT_ID: &str = "b01f9c9d743547bf7c6385ca45fa8af2";
pub const CLOUDFLARE_OAUTH_REDIRECT_URI: &str = "http://127.0.0.1:52731/oauth/cloudflare";
pub const CLOUDFLARE_OAUTH_AUTH_URL: &str = "https://dash.cloudflare.com/oauth2/auth";
pub const CLOUDFLARE_OAUTH_SCOPE: &str = "zone.read dns.read dns.write offline_access";
const CONFIG_FILE: &str = "cloudflare.json";
const AUTO_TTL: u32 = 1;
const RECORD_COMMENT: &str = "Managed by EasyNet";

fn cf_base() -> String {
    std::env::var("EASYNET_CLOUDFLARE_API_BASE").unwrap_or_else(|_| CF_BASE.to_string())
}

fn oauth_token_url() -> String {
    std::env::var("EASYNET_CLOUDFLARE_OAUTH_TOKEN_URL")
        .unwrap_or_else(|_| CF_OAUTH_TOKEN_URL.to_string())
}

fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    refresh_token: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    expires_at: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    oauth_client_id: Option<String>,
    zones: Vec<ZoneConfig>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DnsStatus {
    pub configured: bool,
    pub provider: String,
    #[serde(default)]
    pub oauth: bool,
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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub comment: Option<String>,
}

fn a_record_payload(host: &str, ip: &str) -> Value {
    json!({
        "type": "A",
        "name": host,
        "content": ip,
        "proxied": false,
        "ttl": AUTO_TTL,
        "comment": RECORD_COMMENT,
    })
}

fn a_record_is_current(record: &DnsRecord, ip: &str) -> bool {
    record.rtype == "A"
        && record.content == ip
        && !record.proxied
        && record.ttl == AUTO_TTL
        && record.comment.as_deref() == Some(RECORD_COMMENT)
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
    let data = state::read_secret(&path).map_err(|e| message(e.to_string()))?;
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
    state::write_secret(&config_path(dirs), &data)?;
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
    let response = http
        .request(method, path, body)
        .map_err(|error| message(format!("Cloudflare API error: {error}")))?;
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
        refresh_token: None,
        expires_at: None,
        oauth_client_id: None,
        zones: Vec::new(),
    });
    config.token = token.to_string();
    config.refresh_token = None;
    config.expires_at = None;
    config.oauth_client_id = None;
    config.zones.retain(|zone| zone.domain != domain);
    config.zones.push(ZoneConfig { domain, zone_id });
    config.zones.sort_by(|a, b| a.domain.cmp(&b.domain));
    save_config(dirs, &config)?;
    Ok(DnsStatus {
        configured: true,
        provider: "cloudflare".into(),
        oauth: config.oauth_client_id.is_some(),
        zones: config.zones,
    })
}

/// Deletes all A/AAAA records for an exact hostname created for an EasyNet
/// server. Does nothing when Cloudflare is not configured.
pub fn delete_host_records(dirs: &Dirs, host: &str) -> Result<usize, DnsError> {
    let host = host.trim().to_ascii_lowercase();
    if host.is_empty() || load_config(dirs)?.is_none() {
        return Ok(0);
    }
    let (http, zone) = cf_http(dirs, &host)?;
    let existing = records(dirs, &host)?;
    let mut removed = 0usize;
    for record in existing
        .iter()
        .filter(|record| record.rtype == "A" || record.rtype == "AAAA")
    {
        cf_request(
            &http,
            "DELETE",
            &format!("/zones/{}/dns_records/{}", zone.zone_id, record.id),
            None,
        )?;
        removed += 1;
    }
    Ok(removed)
}

/// Connects a Cloudflare API token without asking the user to type a zone;
/// all accessible zones are discovered automatically and stored locally.
pub fn auth_cloudflare_token(dirs: &Dirs, token: &str) -> Result<DnsStatus, DnsError> {
    let token = token.trim();
    if token.is_empty() || token.chars().any(char::is_whitespace) {
        return Err(message(
            "Cloudflare API token must be a non-empty single line",
        ));
    }
    let zones = list_zones(token)?;
    if zones.is_empty() {
        return Err(message(
            "no Cloudflare zones found for this token (needs Zone:Read and DNS:Edit)",
        ));
    }
    let config = StoredConfig {
        version: 1,
        token: token.to_string(),
        refresh_token: None,
        expires_at: None,
        oauth_client_id: None,
        zones,
    };
    save_config(dirs, &config)?;
    Ok(DnsStatus {
        configured: true,
        provider: "cloudflare".into(),
        oauth: false,
        zones: config.zones,
    })
}

/// Removes the locally stored Cloudflare connection (logout/disconnect).
pub fn logout(dirs: &Dirs) -> Result<DnsStatus, DnsError> {
    match fs::remove_file(config_path(dirs)) {
        Ok(()) => {}
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => return Err(message(error.to_string())),
    }
    status(dirs)
}

pub fn status(dirs: &Dirs) -> Result<DnsStatus, DnsError> {
    match load_config(dirs)? {
        Some(config) => Ok(DnsStatus {
            configured: true,
            provider: "cloudflare".into(),
            oauth: config.oauth_client_id.is_some(),
            zones: config.zones,
        }),
        None => Ok(DnsStatus {
            configured: false,
            provider: "cloudflare".into(),
            oauth: false,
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

fn apply_token_response(
    config: &mut StoredConfig,
    response: &Value,
    client_id: &str,
) -> Result<(), DnsError> {
    let token = response
        .get("access_token")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .ok_or_else(|| message("Cloudflare OAuth response did not include access_token"))?;
    config.token = token.to_string();
    if let Some(refresh) = response
        .get("refresh_token")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        config.refresh_token = Some(refresh.to_string());
    }
    let expires_in = response
        .get("expires_in")
        .and_then(Value::as_u64)
        .unwrap_or(3600);
    config.expires_at = Some(now_unix() + expires_in.saturating_sub(60));
    config.oauth_client_id = Some(client_id.to_string());
    Ok(())
}

fn list_zones(token: &str) -> Result<Vec<ZoneConfig>, DnsError> {
    let http = NativeHttp::new(token.to_string(), cf_base());
    let mut zones = Vec::new();
    for page in 1..=10u32 {
        let result = cf_request(
            &http,
            "GET",
            &format!("/zones?per_page=50&page={page}"),
            None,
        )?;
        let items = result.as_array().cloned().unwrap_or_default();
        for zone in &items {
            let domain = zone
                .get("name")
                .and_then(Value::as_str)
                .map(str::to_ascii_lowercase)
                .unwrap_or_default();
            let zone_id = zone
                .get("id")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string();
            if valid_zone_domain(&domain) && !zone_id.is_empty() {
                zones.push(ZoneConfig { domain, zone_id });
            }
        }
        if items.len() < 50 {
            break;
        }
    }
    zones.sort_by(|a, b| a.domain.cmp(&b.domain));
    zones.dedup_by(|a, b| a.domain == b.domain);
    Ok(zones)
}

#[derive(Debug, Clone)]
pub struct OAuthAuthorization {
    pub auth_url: String,
    pub code_verifier: String,
    pub state: String,
}

fn oauth_random_urlsafe(byte_count: usize) -> Result<String, DnsError> {
    let mut bytes = vec![0u8; byte_count];
    getrandom::getrandom(&mut bytes)
        .map_err(|error| message(format!("cannot generate OAuth verifier: {error}")))?;
    Ok(base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(bytes))
}

fn oauth_challenge(verifier: &str) -> String {
    let digest = Sha256::digest(verifier.as_bytes());
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(digest)
}

/// Starts a Cloudflare Authorization Code + PKCE flow using the shared public
/// client configuration. The returned verifier/state must stay local and is
/// consumed by [`oauth_callback_code`] + [`oauth_exchange`].
pub fn oauth_begin() -> Result<OAuthAuthorization, DnsError> {
    let code_verifier = oauth_random_urlsafe(64)?;
    let state = oauth_random_urlsafe(24)?;
    let challenge = oauth_challenge(&code_verifier);
    let mut url = Url::parse(CLOUDFLARE_OAUTH_AUTH_URL)
        .map_err(|error| message(format!("invalid Cloudflare OAuth endpoint: {error}")))?;
    url.query_pairs_mut()
        .append_pair("response_type", "code")
        .append_pair("client_id", CLOUDFLARE_OAUTH_CLIENT_ID)
        .append_pair("redirect_uri", CLOUDFLARE_OAUTH_REDIRECT_URI)
        .append_pair("scope", CLOUDFLARE_OAUTH_SCOPE)
        .append_pair("code_challenge", &challenge)
        .append_pair("code_challenge_method", "S256")
        .append_pair("state", &state);
    Ok(OAuthAuthorization {
        auth_url: url.to_string(),
        code_verifier,
        state,
    })
}

fn oauth_redirect_matches(url: &Url) -> bool {
    let Ok(expected) = Url::parse(CLOUDFLARE_OAUTH_REDIRECT_URI) else {
        return false;
    };
    url.scheme().eq_ignore_ascii_case(expected.scheme())
        && url.host_str().map(str::to_ascii_lowercase)
            == expected.host_str().map(str::to_ascii_lowercase)
        && url.port_or_known_default() == expected.port_or_known_default()
        && url.path() == expected.path()
}

/// Validates a loopback OAuth callback and extracts the authorization code.
/// Query keys keep the first occurrence so duplicate parameters cannot bypass
/// state/code validation.
pub fn oauth_callback_code(callback_url: &str, expected_state: &str) -> Result<String, DnsError> {
    let url = Url::parse(callback_url.trim()).map_err(|error| {
        message(format!(
            "Cloudflare 未返回授权码，请重试（回调地址无效：{error}）"
        ))
    })?;
    if !oauth_redirect_matches(&url) {
        return Err(message("Cloudflare 登录校验失败（回调地址不匹配），请重试"));
    }
    let mut items: std::collections::HashMap<String, String> = std::collections::HashMap::new();
    for (key, value) in url.query_pairs() {
        items
            .entry(key.into_owned())
            .or_insert_with(|| value.into_owned());
    }
    if let Some(error) = items.get("error").filter(|value| !value.is_empty()) {
        let detail = items
            .get("error_description")
            .filter(|value| !value.is_empty())
            .map(String::as_str)
            .unwrap_or(error);
        return Err(message(format!("Cloudflare 登录失败：{detail}")));
    }
    let code = items
        .get("code")
        .map(|value| value.trim())
        .filter(|value| !value.is_empty())
        .ok_or_else(|| message("Cloudflare 未返回授权码，请重试"))?;
    if items.get("state").map(String::as_str) != Some(expected_state) {
        return Err(message("Cloudflare 登录校验失败（state 不匹配），请重试"));
    }
    Ok(code.to_string())
}

/// Completes Cloudflare OAuth Authorization Code + PKCE exchange, stores tokens
/// locally (mode 600), and loads the user's zones. Only free DNS scopes are used.
pub fn oauth_exchange(
    dirs: &Dirs,
    code: &str,
    code_verifier: &str,
    redirect_uri: &str,
    client_id: &str,
) -> Result<DnsStatus, DnsError> {
    let code = code.trim();
    let code_verifier = code_verifier.trim();
    let redirect_uri = redirect_uri.trim();
    let client_id = client_id.trim();
    if code.is_empty()
        || code_verifier.is_empty()
        || redirect_uri.is_empty()
        || client_id.is_empty()
    {
        return Err(message(
            "OAuth exchange requires code, code_verifier, redirect_uri and client_id",
        ));
    }
    let response = crate::cloud::http::post_form(
        &oauth_token_url(),
        &[
            ("grant_type", "authorization_code"),
            ("code", code),
            ("redirect_uri", redirect_uri),
            ("client_id", client_id),
            ("code_verifier", code_verifier),
        ],
    )?;
    let mut config = StoredConfig {
        version: 1,
        token: String::new(),
        refresh_token: None,
        expires_at: None,
        oauth_client_id: None,
        zones: Vec::new(),
    };
    apply_token_response(&mut config, &response, client_id)?;
    config.zones = list_zones(&config.token)?;
    save_config(dirs, &config)?;
    Ok(DnsStatus {
        configured: true,
        provider: "cloudflare".into(),
        oauth: true,
        zones: config.zones,
    })
}

fn refresh_oauth_if_needed<F>(
    config: &mut StoredConfig,
    now: u64,
    post: F,
) -> Result<bool, DnsError>
where
    F: FnOnce(&str, &[(&str, &str)]) -> Result<Value, crate::cloud::CloudError>,
{
    let (Some(client_id), Some(expires_at)) = (config.oauth_client_id.clone(), config.expires_at)
    else {
        return Ok(false);
    };
    if now + 30 < expires_at {
        return Ok(false);
    }
    let Some(refresh) = config.refresh_token.clone() else {
        return Err(message("Cloudflare OAuth session expired; sign in again"));
    };
    let response = post(
        &oauth_token_url(),
        &[
            ("grant_type", "refresh_token"),
            ("refresh_token", &refresh),
            ("client_id", &client_id),
        ],
    )
    .map_err(|error| {
        message(format!(
            "Cloudflare OAuth refresh failed: {error}; sign in again"
        ))
    })?;
    apply_token_response(config, &response, &client_id)?;
    Ok(true)
}

fn active_config(dirs: &Dirs) -> Result<StoredConfig, DnsError> {
    let mut config = load_config(dirs)?.ok_or_else(|| {
        message("Cloudflare DNS is not configured; sign in or run `dns auth cloudflare` first")
    })?;
    if refresh_oauth_if_needed(&mut config, now_unix(), |url, fields| {
        crate::cloud::http::post_form(url, fields)
    })? {
        save_config(dirs, &config)?;
    }
    Ok(config)
}

fn cf_http(dirs: &Dirs, host: &str) -> Result<(NativeHttp, ZoneConfig), DnsError> {
    let config = active_config(dirs)?;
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
    let payload = a_record_payload(&host, &ip);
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
        if a_record_is_current(primary, &ip) {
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
    let matches = after.iter().any(|record| a_record_is_current(record, &ip));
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
    fn a_record_uses_auto_ttl_and_comment() {
        let payload = a_record_payload("edge.example.com", "203.0.113.10");
        assert_eq!(payload["type"], "A");
        assert_eq!(payload["name"], "edge.example.com");
        assert_eq!(payload["content"], "203.0.113.10");
        assert_eq!(payload["proxied"], false);
        assert_eq!(payload["ttl"], AUTO_TTL);
        assert_eq!(payload["comment"], RECORD_COMMENT);
        let record: DnsRecord = serde_json::from_value(json!({
            "id": "r1",
            "type": "A",
            "name": "edge.example.com",
            "content": "203.0.113.10",
            "proxied": false,
            "ttl": 1,
            "comment": "Managed by EasyNet"
        }))
        .unwrap();
        assert!(a_record_is_current(&record, "203.0.113.10"));
        let old_ttl: DnsRecord = serde_json::from_value(json!({
            "id": "r1",
            "type": "A",
            "name": "edge.example.com",
            "content": "203.0.113.10",
            "proxied": false,
            "ttl": 120
        }))
        .unwrap();
        assert!(!a_record_is_current(&old_ttl, "203.0.113.10"));
    }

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
    fn oauth_token_response_updates_oauth_fields() {
        let mut config = StoredConfig {
            version: 1,
            token: String::new(),
            refresh_token: None,
            expires_at: None,
            oauth_client_id: None,
            zones: vec![],
        };
        apply_token_response(
            &mut config,
            &json!({
                "access_token": "access-1",
                "refresh_token": "refresh-1",
                "expires_in": 3600
            }),
            "client-1",
        )
        .unwrap();
        assert_eq!(config.token, "access-1");
        assert_eq!(config.refresh_token.as_deref(), Some("refresh-1"));
        assert_eq!(config.oauth_client_id.as_deref(), Some("client-1"));
        assert!(config.expires_at.unwrap() > now_unix());
    }

    #[test]
    fn expired_oauth_refresh_rotates_tokens_and_persists() {
        let temp = tempfile::tempdir().unwrap();
        let dirs = Dirs {
            root: temp.path().join("state"),
        };
        let initial = StoredConfig {
            version: 1,
            token: "old-access".into(),
            refresh_token: Some("old-refresh".into()),
            expires_at: Some(100),
            oauth_client_id: Some("client-1".into()),
            zones: vec![ZoneConfig {
                domain: "example.com".into(),
                zone_id: "z1".into(),
            }],
        };
        save_config(&dirs, &initial).unwrap();
        let mut loaded = load_config(&dirs).unwrap().unwrap();
        let mut captured_url = String::new();
        let mut captured_fields: Vec<(String, String)> = Vec::new();
        let refreshed = refresh_oauth_if_needed(&mut loaded, 80, |url, fields| {
            captured_url = url.to_string();
            captured_fields = fields
                .iter()
                .map(|(key, value)| (key.to_string(), value.to_string()))
                .collect();
            Ok(json!({
                "access_token": "new-access",
                "refresh_token": "new-refresh",
                "expires_in": 3600
            }))
        })
        .unwrap();
        assert!(refreshed);
        assert!(captured_url.ends_with("/oauth2/token"));
        assert!(captured_fields.contains(&("grant_type".into(), "refresh_token".into())));
        assert!(captured_fields.contains(&("refresh_token".into(), "old-refresh".into())));
        assert!(captured_fields.contains(&("client_id".into(), "client-1".into())));
        assert_eq!(loaded.token, "new-access");
        assert_eq!(loaded.refresh_token.as_deref(), Some("new-refresh"));
        assert!(loaded.expires_at.unwrap() > 80);
        save_config(&dirs, &loaded).unwrap();
        let persisted = load_config(&dirs).unwrap().unwrap();
        assert_eq!(persisted.token, "new-access");
        assert_eq!(persisted.refresh_token.as_deref(), Some("new-refresh"));
        assert_eq!(persisted.zones[0].zone_id, "z1");

        // Fresh tokens must not trigger another refresh request.
        let unchanged = refresh_oauth_if_needed(&mut loaded, 80, |_, _| {
            panic!("fresh OAuth token should not refresh")
        })
        .unwrap();
        assert!(!unchanged);
    }

    #[test]
    fn expired_oauth_without_refresh_token_fails_closed() {
        let mut config = StoredConfig {
            version: 1,
            token: "old-access".into(),
            refresh_token: None,
            expires_at: Some(100),
            oauth_client_id: Some("client-1".into()),
            zones: vec![],
        };
        let error = refresh_oauth_if_needed(&mut config, 80, |_, _| {
            panic!("missing refresh token should fail before network")
        })
        .unwrap_err();
        assert!(error.0.contains("expired"), "{}", error.0);
    }

    #[test]
    fn selects_longest_matching_zone() {
        let config = StoredConfig {
            version: 1,
            token: "x".into(),
            refresh_token: None,
            expires_at: None,
            oauth_client_id: None,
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

    #[test]
    fn oauth_begin_builds_pkce_authorization_url() {
        let flow = oauth_begin().unwrap();
        let url = Url::parse(&flow.auth_url).unwrap();
        assert_eq!(url.host_str(), Some("dash.cloudflare.com"));
        let items: std::collections::HashMap<_, _> = url.query_pairs().into_owned().collect();
        assert_eq!(items["response_type"], "code");
        assert_eq!(items["client_id"], CLOUDFLARE_OAUTH_CLIENT_ID);
        assert_eq!(items["redirect_uri"], CLOUDFLARE_OAUTH_REDIRECT_URI);
        assert_eq!(items["scope"], CLOUDFLARE_OAUTH_SCOPE);
        assert_eq!(items["code_challenge_method"], "S256");
        assert_eq!(
            items["code_challenge"],
            oauth_challenge(&flow.code_verifier)
        );
        assert_eq!(items["state"], flow.state);
    }

    #[test]
    fn oauth_callback_validates_redirect_state_and_errors() {
        let flow = oauth_begin().unwrap();
        let callback = format!(
            "{}?code=abc123&state={}&state=second",
            CLOUDFLARE_OAUTH_REDIRECT_URI, flow.state
        );
        assert_eq!(
            oauth_callback_code(&callback, &flow.state).unwrap(),
            "abc123"
        );
        assert!(oauth_callback_code(&callback, "wrong").is_err());
        let wrong_path = format!(
            "http://127.0.0.1:52731/oauth/other?code=abc&state={}",
            flow.state
        );
        assert!(oauth_callback_code(&wrong_path, &flow.state).is_err());
        let denied = format!(
            "{}?error=access_denied&error_description=user%20denied&state={}",
            CLOUDFLARE_OAUTH_REDIRECT_URI, flow.state
        );
        let error = oauth_callback_code(&denied, &flow.state).unwrap_err();
        assert!(error.0.contains("user denied"), "{}", error.0);
    }
}
