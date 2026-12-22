//! Bring-your-own-cloud (BYOC) provisioning abstraction.
//!
//! Providers implement [`Provider`]; provider credentials and per-instance
//! metadata live under the private local state directory (`<state>/providers`
//! and `<state>/cloud`, mode 600), never in the repository.

pub mod http;
pub mod vultr;

use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::state::{self, Dirs, StateError};
use crate::store::Store;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DailyTraffic {
    pub date: String,
    pub incoming_bytes: u64,
    pub outgoing_bytes: u64,
}

pub const PROVIDERS: &[&str] = &["vultr"];

#[derive(Debug)]
pub enum CloudError {
    Message(String),
    Http { status: u16, message: String },
}

impl fmt::Display for CloudError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Message(message) => f.write_str(message),
            Self::Http { status, message } => {
                if message.trim().is_empty() {
                    write!(f, "provider HTTP {status}")
                } else {
                    write!(f, "provider HTTP {status}: {message}")
                }
            }
        }
    }
}

impl std::error::Error for CloudError {}

impl From<StateError> for CloudError {
    fn from(error: StateError) -> Self {
        Self::Message(error.to_string())
    }
}

pub fn message(message: impl Into<String>) -> CloudError {
    CloudError::Message(message.into())
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Plan {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub vcpu_count: u32,
    pub ram_mb: u64,
    pub disk_gb: u64,
    pub monthly_usd: f64,
    pub hourly_usd: f64,
    pub locations: Vec<String>,
    pub bandwidth_gb: u64,
    pub supports_ipv4: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Region {
    pub id: String,
    pub city: String,
    pub country: String,
    pub continent: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OsImage {
    pub id: u32,
    pub name: String,
    pub family: String,
    pub arch: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CloudInstance {
    pub id: String,
    pub label: String,
    pub hostname: String,
    pub region: String,
    pub plan: String,
    pub status: String,
    pub power_status: String,
    pub main_ip: String,
    pub os: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CreateRequest {
    pub label: String,
    pub hostname: String,
    pub region: String,
    pub plan: String,
    pub os_id: u32,
    pub ssh_key_ids: Vec<String>,
    /// Never enable provider backups by default (explicit cost decision).
    pub backups: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BillingItem {
    pub description: String,
    pub product: String,
    pub start_date: String,
    pub end_date: String,
    pub units: f64,
    pub unit_type: String,
    pub unit_price: String,
    pub total: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BillingHistoryEntry {
    pub id: u64,
    pub date: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub description: String,
    pub amount: String,
    pub balance: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AccountBilling {
    pub balance: String,
    pub pending_charges: String,
    pub last_payment_date: String,
    pub last_payment_amount: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProviderBilling {
    pub provider: String,
    pub account: AccountBilling,
    pub pending: Vec<BillingItem>,
    pub history: Vec<BillingHistoryEntry>,
    pub synced_unix: u64,
}

/// Cloud provider abstraction. Add new providers by implementing this trait and
/// registering them in [`provider`].
pub trait Provider {
    fn name(&self) -> &'static str;
    fn plans(&self) -> Result<Vec<Plan>, CloudError>;
    fn regions(&self) -> Result<Vec<Region>, CloudError>;
    fn os_images(&self) -> Result<Vec<OsImage>, CloudError>;
    fn instances(&self) -> Result<Vec<CloudInstance>, CloudError>;
    fn ensure_ssh_key(&self, name: &str, public_key: &str) -> Result<String, CloudError>;
    fn create_instance(&self, request: &CreateRequest) -> Result<CloudInstance, CloudError>;
    fn get_instance(&self, id: &str) -> Result<Option<CloudInstance>, CloudError>;
    fn delete_instance(&self, id: &str) -> Result<(), CloudError>;
    /// Validates that the configured credentials are accepted by the
    /// provider. Defaults to an authenticated instance-list request.
    fn validate(&self) -> Result<(), CloudError> {
        self.instances().map(|_| ())
    }
    /// Per-day byte counters, ordered by date.
    fn traffic(&self, _id: &str) -> Result<Vec<DailyTraffic>, CloudError> {
        Err(message("instance traffic unavailable"))
    }
    fn firewall(&self, _id: &str) -> Result<String, CloudError> {
        Err(message("cloud firewall unavailable"))
    }
    /// Live account billing and usage from the provider.
    fn billing(&self) -> Result<ProviderBilling, CloudError>;
}

/// Metadata recorded for every instance created by EasyNet.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CloudMeta {
    pub version: u32,
    pub provider: String,
    pub server: String,
    pub instance_id: String,
    pub label: String,
    pub host: String,
    pub region: String,
    pub plan: String,
    pub os_id: u32,
    pub monthly_usd: f64,
    pub hourly_usd: f64,
    pub created_unix: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub account_id: Option<String>,
}

fn provider_key_path(dirs: &Dirs, provider: &str) -> PathBuf {
    dirs.root.join("providers").join(format!("{provider}.key"))
}

fn env_key_name(provider: &str) -> Option<&'static str> {
    match provider {
        "vultr" => Some("EASYNET_VULTR_API_KEY"),
        _ => None,
    }
}

/// Saves a provider API key in `<state>/providers/<provider>.key` (mode 600).
pub fn store_key(dirs: &Dirs, provider: &str, key: &str) -> Result<PathBuf, CloudError> {
    if !PROVIDERS.contains(&provider) {
        return Err(message(format!(
            "unknown cloud provider {provider:?} (available: {})",
            PROVIDERS.join(", ")
        )));
    }
    let key = key.trim();
    if key.is_empty() || key.chars().any(char::is_whitespace) {
        return Err(message(
            "API key must be a non-empty single line without whitespace",
        ));
    }
    dirs.ensure_root()?;
    let path = provider_key_path(dirs, provider);
    state::write_secret(&path, format!("{key}\n").as_bytes())?;
    Ok(path)
}

/// Removes the locally stored provider API key (logout). Returns whether a file was removed.
pub fn clear_key(dirs: &Dirs, provider: &str) -> Result<bool, CloudError> {
    if !PROVIDERS.contains(&provider) {
        return Err(message(format!("unknown cloud provider {provider:?}")));
    }
    let path = provider_key_path(dirs, provider);
    match fs::remove_file(&path) {
        Ok(()) => Ok(true),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(message(error.to_string())),
    }
}

/// Resolves an API key from the environment or the private local state file.
pub fn load_key(dirs: &Dirs, provider: &str) -> Result<String, CloudError> {
    let env_name = env_key_name(provider)
        .ok_or_else(|| message(format!("unknown cloud provider {provider:?}")))?;
    if let Ok(value) = std::env::var(env_name) {
        let value = value.trim();
        if !value.is_empty() {
            return Ok(value.to_string());
        }
    }
    let path = provider_key_path(dirs, provider);
    let bytes = state::read_secret(&path).map_err(|_| {
        message(format!(
            "missing {env_name} or provider key file {}; run: easynet-controller cloud auth {provider} --key-file FILE",
            path.display()
        ))
    })?;
    let data = String::from_utf8(bytes).map_err(|_| message("provider key file is not UTF-8"))?;
    let value = data.trim();
    if value.is_empty() {
        return Err(message(format!(
            "provider key file {} is empty",
            path.display()
        )));
    }
    Ok(value.to_string())
}

pub fn provider_with_key(name: &str, key: &str) -> Result<Box<dyn Provider>, CloudError> {
    match name {
        "vultr" => Ok(Box::new(vultr::Vultr::new(key.trim().to_string()))),
        other => Err(message(format!(
            "unknown cloud provider {other:?} (available: {})",
            PROVIDERS.join(", ")
        ))),
    }
}

pub fn provider(dirs: &Dirs, name: &str) -> Result<Box<dyn Provider>, CloudError> {
    match name {
        "vultr" => {
            let key = load_key(dirs, "vultr")?;
            Ok(Box::new(vultr::Vultr::new(key)))
        }
        other => Err(message(format!(
            "unknown cloud provider {other:?} (available: {})",
            PROVIDERS.join(", ")
        ))),
    }
}

fn cloud_meta_path(dirs: &Dirs, server: &str) -> PathBuf {
    dirs.root.join("cloud").join(format!("{server}.json"))
}

fn cloud_meta_key(server: &str) -> String {
    format!("cloud:{server}")
}

fn validate_meta(meta: CloudMeta) -> Result<CloudMeta, CloudError> {
    if meta.version != 1 {
        return Err(message("unsupported cloud metadata version"));
    }
    Ok(meta)
}

pub fn save_meta(dirs: &Dirs, meta: &CloudMeta) -> Result<(), CloudError> {
    if !crate::inventory::valid_id(&meta.server) {
        return Err(message(format!("invalid server name {:?}", meta.server)));
    }
    let store = Store::open(dirs).map_err(|e| message(e.to_string()))?;
    store
        .put(&cloud_meta_key(&meta.server), meta)
        .map_err(|e| message(e.to_string()))
}

pub fn load_meta(dirs: &Dirs, server: &str) -> Result<Option<CloudMeta>, CloudError> {
    if !crate::inventory::valid_id(server) {
        return Err(message(format!("invalid server name {server:?}")));
    }
    let store = Store::open(dirs).map_err(|e| message(e.to_string()))?;
    let key = cloud_meta_key(server);
    let legacy = cloud_meta_path(dirs, server);
    if store
        .get::<CloudMeta>(&key)
        .map_err(|e| message(e.to_string()))?
        .is_none()
        && legacy.is_file()
    {
        store
            .import_legacy::<CloudMeta>(&key, &legacy)
            .map_err(|e| message(e.to_string()))?;
    }
    let meta = store
        .get::<CloudMeta>(&key)
        .map_err(|e| message(e.to_string()))?;
    match meta {
        Some(meta) => validate_meta(meta).map(Some),
        None => Ok(None),
    }
}

/// Lists local metadata for instances created by EasyNet (never provider-wide
/// instances). Used by clients to offer safe destroy actions.
pub fn list_meta(dirs: &Dirs) -> Result<Vec<CloudMeta>, CloudError> {
    let store = Store::open(dirs).map_err(|e| message(e.to_string()))?;
    let dir = dirs.root.join("cloud");
    if dir.is_dir() {
        let paths: Vec<PathBuf> = fs::read_dir(&dir)
            .map_err(|e| message(e.to_string()))?
            .filter_map(|entry| entry.ok().map(|entry| entry.path()))
            .filter(|path| path.extension().and_then(|ext| ext.to_str()) == Some("json"))
            .collect();
        for path in paths {
            if let Some(stem) = path.file_stem().and_then(|stem| stem.to_str()) {
                let _ = load_meta(dirs, stem)?;
            }
        }
    }
    let mut metas = Vec::new();
    for key in store
        .keys_with_prefix("cloud:")
        .map_err(|e| message(e.to_string()))?
    {
        if let Some(meta) = store
            .get::<CloudMeta>(&key)
            .map_err(|e| message(e.to_string()))?
        {
            metas.push(validate_meta(meta)?);
        }
    }
    metas.sort_by(|a, b| a.server.cmp(&b.server));
    Ok(metas)
}

pub fn remove_meta(dirs: &Dirs, server: &str) -> Result<(), CloudError> {
    if !crate::inventory::valid_id(server) {
        return Err(message(format!("invalid server name {server:?}")));
    }
    let store = Store::open(dirs).map_err(|e| message(e.to_string()))?;
    store
        .remove(&cloud_meta_key(server))
        .map_err(|e| message(e.to_string()))?;
    let path = cloud_meta_path(dirs, server);
    match fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(message(error.to_string())),
    }
}

pub fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or(0)
}

pub fn local_public_key(path: &Path) -> Result<String, CloudError> {
    let data = fs::read_to_string(path)
        .map_err(|e| message(format!("cannot read public key {}: {e}", path.display())))?;
    let key = data.trim();
    if key.is_empty() || key.contains('\n') {
        return Err(message(format!(
            "public key {} must be a single OpenSSH public key line",
            path.display()
        )));
    }
    Ok(key.to_string())
}
