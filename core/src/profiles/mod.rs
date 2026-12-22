//! Imported subscription profiles and their local-only storage.
//!
//! Phase 1 defines the storage contract and helpers; subscription fetching and
//! format parsing are implemented in Phase 2 (see docs/design/client-profiles.md).

use std::fmt;
use std::fs;
use std::io;
use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::state::{self, Dirs};

pub mod fetch;
pub mod parse;
pub mod service;

pub const ID_PREFIX: &str = "sub-";
pub const INDEX_FILE: &str = "index.json";

#[derive(Debug)]
pub enum ProfileError {
    InvalidId(String),
    InvalidData(String),
    Fetch(String),
    State(state::StateError),
    Io(io::Error),
    Json(serde_json::Error),
}

impl fmt::Display for ProfileError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidId(id) => write!(f, "invalid profile id {id:?} (expected sub-<id>)"),
            Self::InvalidData(message) => f.write_str(message),
            Self::Fetch(message) => f.write_str(message),
            Self::State(error) => error.fmt(f),
            Self::Io(error) => error.fmt(f),
            Self::Json(error) => error.fmt(f),
        }
    }
}

impl std::error::Error for ProfileError {}

impl From<state::StateError> for ProfileError {
    fn from(error: state::StateError) -> Self {
        Self::State(error)
    }
}

impl From<io::Error> for ProfileError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

impl From<serde_json::Error> for ProfileError {
    fn from(error: serde_json::Error) -> Self {
        Self::Json(error)
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct RefreshState {
    pub unix: u64,
    pub etag: String,
    pub last_modified: String,
    pub error: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct ProfileNode {
    pub id: String,
    pub name: String,
    pub protocol: String,
    pub supported: bool,
    pub risk: String,
    pub risk_reason: String,
    /// ISO 3166-1 alpha-2 country code derived from the node name flag or
    /// best-effort geolocation of its server address.
    pub country_code: String,
    pub country: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct NodeLatency {
    pub id: String,
    pub latency_ms: Option<u64>,
    pub error: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct ImportedProfile {
    pub id: String,
    pub name: String,
    pub source_kind: String,
    pub source_url: String,
    pub source_format: String,
    pub engine: String,
    pub created_at: u64,
    pub updated_at: u64,
    pub last_refresh: RefreshState,
    pub nodes: Vec<ProfileNode>,
    pub selected_node_id: String,
    pub warnings: Vec<String>,
    pub error: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ProfileSummary {
    pub id: String,
    pub name: String,
    pub source_format: String,
    pub engine: String,
    pub node_count: usize,
    pub supported_node_count: usize,
    pub updated_at: u64,
    pub error: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct ProfileIndex {
    pub version: u32,
    pub profiles: Vec<ProfileSummary>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProfileFile {
    Raw,
    Meta,
    Parsed,
    RenderedSingBox,
}

impl ProfileFile {
    pub const fn relative(self) -> &'static str {
        match self {
            Self::Raw => "raw",
            Self::Meta => "meta.json",
            Self::Parsed => "parsed.json",
            Self::RenderedSingBox => "rendered/singbox.json",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct QrMatrix {
    pub width: usize,
    pub lines: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SubscriptionLink {
    pub format: String,
    pub url: String,
    pub qr_payload: String,
    pub qr: QrMatrix,
}

#[derive(Debug, Deserialize)]
struct ServerLinksPayload {
    links: Vec<ServerLinkInput>,
}

#[derive(Debug, Deserialize)]
struct ServerLinkInput {
    format: String,
    url: String,
}

pub fn valid_profile_id(id: &str) -> bool {
    let Some(rest) = id.strip_prefix(ID_PREFIX) else {
        return false;
    };
    !rest.is_empty()
        && id.len() <= 64
        && rest
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

pub fn subscriptions_root(dirs: &Dirs) -> PathBuf {
    dirs.subscriptions()
}

pub fn index_path(dirs: &Dirs) -> PathBuf {
    subscriptions_root(dirs).join(INDEX_FILE)
}

pub fn profile_dir(dirs: &Dirs, id: &str) -> Result<PathBuf, ProfileError> {
    if !valid_profile_id(id) {
        return Err(ProfileError::InvalidId(id.to_string()));
    }
    Ok(subscriptions_root(dirs).join(id))
}

fn ensure_private_dir(path: &Path) -> Result<(), ProfileError> {
    if !path.exists() {
        fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(path)?;
    }
    let metadata = fs::symlink_metadata(path)?;
    if !metadata.file_type().is_dir() {
        return Err(ProfileError::InvalidData(format!(
            "{} must be a directory",
            path.display()
        )));
    }
    if metadata.permissions().mode() & 0o077 != 0 {
        return Err(ProfileError::InvalidData(format!(
            "{} must not be accessible by group/others",
            path.display()
        )));
    }
    Ok(())
}

pub fn ensure_store(dirs: &Dirs) -> Result<(), ProfileError> {
    let root = subscriptions_root(dirs);
    if !root.exists() {
        fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(&root)?;
    }
    let metadata = fs::symlink_metadata(&root)?;
    if !metadata.file_type().is_dir() {
        return Err(ProfileError::InvalidData(format!(
            "{} must be a directory",
            root.display()
        )));
    }
    if metadata.permissions().mode() & 0o077 != 0 {
        return Err(ProfileError::InvalidData(format!(
            "{} must not be accessible by group/others",
            root.display()
        )));
    }
    Ok(())
}

pub fn profile_file_path(
    dirs: &Dirs,
    id: &str,
    file: ProfileFile,
) -> Result<PathBuf, ProfileError> {
    let dir = profile_dir(dirs, id)?;
    Ok(dir.join(file.relative()))
}

pub fn write_profile_file(
    dirs: &Dirs,
    id: &str,
    file: ProfileFile,
    data: &[u8],
) -> Result<PathBuf, ProfileError> {
    ensure_store(dirs)?;
    let dir = profile_dir(dirs, id)?;
    ensure_private_dir(&dir)?;
    if file == ProfileFile::RenderedSingBox {
        ensure_private_dir(&dir.join("rendered"))?;
    }
    let path = dir.join(file.relative());
    state::write_secret(&path, data)?;
    Ok(path)
}

pub fn read_profile_file(
    dirs: &Dirs,
    id: &str,
    file: ProfileFile,
) -> Result<Option<Vec<u8>>, ProfileError> {
    let path = profile_file_path(dirs, id, file)?;
    match state::read_secret(&path) {
        Ok(data) => Ok(Some(data)),
        Err(state::StateError::Io(error)) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(ProfileError::InvalidData(error.to_string())),
    }
}

pub fn load_profile(dirs: &Dirs, id: &str) -> Result<Option<ImportedProfile>, ProfileError> {
    let Some(data) = read_profile_file(dirs, id, ProfileFile::Meta)? else {
        return Ok(None);
    };
    Ok(Some(serde_json::from_slice(&data)?))
}

pub fn save_profile(dirs: &Dirs, profile: &ImportedProfile) -> Result<(), ProfileError> {
    if !valid_profile_id(&profile.id) {
        return Err(ProfileError::InvalidId(profile.id.clone()));
    }
    let data = serde_json::to_vec_pretty(profile)?;
    write_profile_file(dirs, &profile.id, ProfileFile::Meta, &data)?;
    rebuild_index(dirs)?;
    Ok(())
}

pub fn list_profiles(dirs: &Dirs) -> Result<Vec<ImportedProfile>, ProfileError> {
    if !subscriptions_root(dirs).exists() {
        return Ok(Vec::new());
    }
    ensure_store(dirs)?;
    let mut profiles = Vec::new();
    for entry in fs::read_dir(subscriptions_root(dirs))? {
        let entry = entry?;
        let name = entry.file_name();
        let Some(id) = name.to_str() else { continue };
        if !valid_profile_id(id) {
            continue;
        }
        if !entry.file_type()?.is_dir() {
            continue;
        }
        if let Some(profile) = load_profile(dirs, id)? {
            profiles.push(profile);
        }
    }
    // Keep the subscription list in a stable order: selecting a node or
    // refreshing updates `updated_at`, which must not reorder the list.
    profiles.sort_by(|a, b| {
        b.created_at
            .cmp(&a.created_at)
            .then_with(|| a.id.cmp(&b.id))
    });
    Ok(profiles)
}

pub fn summarize(profile: &ImportedProfile) -> ProfileSummary {
    ProfileSummary {
        id: profile.id.clone(),
        name: profile.name.clone(),
        source_format: profile.source_format.clone(),
        engine: profile.engine.clone(),
        node_count: profile.nodes.len(),
        supported_node_count: profile.nodes.iter().filter(|node| node.supported).count(),
        updated_at: profile.updated_at,
        error: profile.error.clone(),
    }
}

pub fn rebuild_index(dirs: &Dirs) -> Result<ProfileIndex, ProfileError> {
    let _lock = state::lock_exclusive(&subscriptions_root(dirs).join("index.lock"))?;
    let profiles = list_profiles(dirs)?
        .iter()
        .map(summarize)
        .collect::<Vec<_>>();
    let index = ProfileIndex {
        version: 1,
        profiles,
    };
    ensure_store(dirs)?;
    state::write_private(
        &index_path(dirs),
        serde_json::to_vec_pretty(&index)?.as_slice(),
    )?;
    Ok(index)
}

pub fn read_index(dirs: &Dirs) -> Result<Option<ProfileIndex>, ProfileError> {
    let path = index_path(dirs);
    match fs::read(&path) {
        Ok(data) => Ok(Some(serde_json::from_slice(&data)?)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(ProfileError::Io(error)),
    }
}

pub fn delete_profile(dirs: &Dirs, id: &str) -> Result<bool, ProfileError> {
    let dir = profile_dir(dirs, id)?;
    let exists = match fs::symlink_metadata(&dir) {
        Ok(metadata) => {
            if !metadata.file_type().is_dir() {
                return Err(ProfileError::InvalidData(format!(
                    "{} is not a directory",
                    dir.display()
                )));
            }
            true
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => false,
        Err(error) => return Err(ProfileError::Io(error)),
    };
    if exists {
        fs::remove_dir_all(&dir)?;
        rebuild_index(dirs)?;
    }
    Ok(exists)
}

/// Masks path/query secrets for logs and non-explicit UI.
pub fn redact_url(url: &str) -> String {
    let trimmed = url.trim();
    let Some((scheme, rest)) = trimmed.split_once("://") else {
        return "<redacted>".to_string();
    };
    let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
    let host = authority.rsplit('@').next().unwrap_or_default();
    if host.is_empty() {
        "<redacted>".to_string()
    } else {
        format!("{scheme}://{host}/…")
    }
}

/// Encodes data as a compact UTF-8 half-block QR code matrix (with 2-module
/// quiet zone). The shared UI renders each line as a monospace row.
pub fn qr_matrix(data: &str) -> Result<QrMatrix, ProfileError> {
    let code = qrcode::QrCode::new(data.as_bytes())
        .map_err(|error| ProfileError::InvalidData(format!("invalid QR data: {error}")))?;
    let width = code.width();
    let colors = code.to_colors();
    let quiet = 2usize;
    let total = width + quiet * 2;
    let dark = |x: usize, y: usize| -> bool {
        if x < quiet || y < quiet || x >= width + quiet || y >= width + quiet {
            return false;
        }
        colors[(y - quiet) * width + (x - quiet)] != qrcode::Color::Light
    };
    let mut lines = Vec::with_capacity(total.div_ceil(2));
    let mut y = 0;
    while y < total {
        let mut line = String::with_capacity(total * 3);
        for x in 0..total {
            let top = dark(x, y);
            let bottom = y + 1 < total && dark(x, y + 1);
            line.push(match (top, bottom) {
                (true, true) => '█',
                (true, false) => '▀',
                (false, true) => '▄',
                (false, false) => ' ',
            });
        }
        lines.push(line);
        y += 2;
    }
    Ok(QrMatrix {
        width: total,
        lines,
    })
}

fn valid_http_url(url: &str) -> bool {
    let trimmed = url.trim();
    if trimmed.is_empty()
        || trimmed
            .chars()
            .any(|ch| ch.is_control() || ch.is_whitespace())
    {
        return false;
    }
    let Some(rest) = trimmed
        .strip_prefix("https://")
        .or_else(|| trimmed.strip_prefix("http://"))
    else {
        return false;
    };
    !rest.is_empty() && !rest.starts_with('/')
}

/// Parses the JSON emitted by `server/show_subscription.sh --json`, validates
/// links and attaches QR matrices.
pub fn parse_server_links(raw: &str) -> Result<Vec<SubscriptionLink>, String> {
    let payload: ServerLinksPayload = serde_json::from_str(raw.trim())
        .map_err(|error| format!("invalid subscription links response: {error}"))?;
    let mut links = Vec::with_capacity(payload.links.len());
    let mut seen = Vec::new();
    for input in payload.links {
        let format = input.format.trim().to_ascii_lowercase();
        if !matches!(format.as_str(), "uri" | "clash" | "singbox") {
            return Err(format!("unsupported subscription link format {format:?}"));
        }
        if seen.iter().any(|item| item == &format) {
            return Err(format!("duplicate subscription link format {format:?}"));
        }
        let url = input.url.trim().to_string();
        if !valid_http_url(&url) {
            return Err(format!("invalid subscription URL for {format}"));
        }
        let qr = qr_matrix(&url).map_err(|error| error.to_string())?;
        seen.push(format.clone());
        links.push(SubscriptionLink {
            format,
            qr_payload: url.clone(),
            url,
            qr,
        });
    }
    links.sort_by_key(|link| match link.format.as_str() {
        "uri" => 0,
        "clash" => 1,
        "singbox" => 2,
        _ => 3,
    });
    if links.is_empty() {
        return Err("subscription links response contained no links".to_string());
    }
    Ok(links)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    fn temp_dirs(name: &str) -> (Dirs, PathBuf) {
        let root = std::env::temp_dir().join(format!(
            "easynet-profiles-{name}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&root).unwrap();
        fs::set_permissions(&root, fs::Permissions::from_mode(0o700)).unwrap();
        let dirs = Dirs::resolve(Some(root.to_str().unwrap())).unwrap();
        (dirs, root)
    }

    #[test]
    fn profile_ids_reject_traversal_and_foreign_prefixes() {
        assert!(valid_profile_id("sub-demo_1"));
        assert!(!valid_profile_id("demo"));
        assert!(!valid_profile_id("sub-../escape"));
        assert!(!valid_profile_id("sub-"));
        assert!(!valid_profile_id("sub-abc/def"));
        let (dirs, root) = temp_dirs("ids");
        assert!(profile_dir(&dirs, "../inventory").is_err());
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn profile_store_roundtrips_meta_index_and_private_permissions() {
        let (dirs, root) = temp_dirs("roundtrip");
        dirs.ensure_root().unwrap();
        let profile = ImportedProfile {
            id: "sub-demo".into(),
            name: "Demo".into(),
            source_kind: "url".into(),
            source_url: "https://subscription.example.com/secret-token".into(),
            source_format: "singbox".into(),
            engine: "sing-box".into(),
            created_at: 1,
            updated_at: 2,
            nodes: vec![ProfileNode {
                id: "n1".into(),
                name: "Node 1".into(),
                protocol: "vless".into(),
                supported: true,
                risk: "recommended".into(),
                risk_reason: String::new(),
                country_code: String::new(),
                country: String::new(),
            }],
            selected_node_id: "n1".into(),
            ..Default::default()
        };
        save_profile(&dirs, &profile).unwrap();
        assert_eq!(
            load_profile(&dirs, "sub-demo").unwrap(),
            Some(profile.clone())
        );
        let index = read_index(&dirs).unwrap().unwrap();
        assert_eq!(index.version, 1);
        assert_eq!(index.profiles.len(), 1);
        assert_eq!(index.profiles[0].node_count, 1);
        assert_eq!(index.profiles[0].supported_node_count, 1);
        assert!(
            !serde_json::to_string(&index)
                .unwrap()
                .contains("secret-token")
        );

        let meta_path = profile_file_path(&dirs, "sub-demo", ProfileFile::Meta).unwrap();
        let index_path = index_path(&dirs);
        assert_eq!(
            fs::metadata(&meta_path).unwrap().permissions().mode() & 0o777,
            0o600
        );
        assert_eq!(
            fs::metadata(&index_path).unwrap().permissions().mode() & 0o777,
            0o600
        );
        assert_eq!(
            fs::metadata(profile_dir(&dirs, "sub-demo").unwrap())
                .unwrap()
                .permissions()
                .mode()
                & 0o777,
            0o700
        );

        assert_eq!(list_profiles(&dirs).unwrap(), vec![profile.clone()]);
        assert!(delete_profile(&dirs, "sub-demo").unwrap());
        assert!(load_profile(&dirs, "sub-demo").unwrap().is_none());
        assert!(list_profiles(&dirs).unwrap().is_empty());
        assert!(!delete_profile(&dirs, "sub-demo").unwrap());
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn profile_files_are_written_privately() {
        let (dirs, root) = temp_dirs("files");
        dirs.ensure_root().unwrap();
        let raw = write_profile_file(&dirs, "sub-files", ProfileFile::Raw, b"payload").unwrap();
        let rendered = write_profile_file(
            &dirs,
            "sub-files",
            ProfileFile::RenderedSingBox,
            br#"{"outbounds":[]}"#,
        )
        .unwrap();
        assert_eq!(fs::read(&raw).unwrap(), b"payload");
        assert_eq!(
            fs::metadata(&raw).unwrap().permissions().mode() & 0o777,
            0o600
        );
        assert_eq!(
            fs::metadata(&rendered).unwrap().permissions().mode() & 0o777,
            0o600
        );
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn qr_matrix_has_quiet_zone_and_half_block_rows() {
        let qr = qr_matrix("https://edge.example.com/sub/token").unwrap();
        assert!(qr.width >= 21 + 4);
        assert_eq!(qr.lines.len(), qr.width.div_ceil(2));
        assert!(qr.lines.iter().all(|line| line.chars().count() == qr.width));
        assert!(qr.lines.iter().any(|line| line.contains('█')));
        assert!(qr.lines[0].chars().all(|ch| ch == ' '));
        assert!(qr_matrix(&"x".repeat(5000)).is_err());
    }

    #[test]
    fn server_links_json_is_validated_and_enriched() {
        let raw = r#"{
            "links": [
                {"format": "singbox", "url": "https://edge.example.com/s/token/singbox"},
                {"format": "uri", "url": "https://edge.example.com/s/token/sub"},
                {"format": "clash", "url": "https://edge.example.com/s/token/clash"}
            ]
        }"#;
        let links = parse_server_links(raw).unwrap();
        assert_eq!(
            links
                .iter()
                .map(|link| link.format.as_str())
                .collect::<Vec<_>>(),
            vec!["uri", "clash", "singbox"]
        );
        assert_eq!(links[0].qr_payload, links[0].url);
        assert!(!links[0].qr.lines.is_empty());
        assert!(
            parse_server_links(r#"{"links":[{"format":"uri","url":"file:///etc/passwd"}]}"#)
                .is_err()
        );
        assert!(parse_server_links("not json").is_err());
    }

    #[test]
    fn redact_url_hides_path_query_and_userinfo() {
        assert_eq!(
            redact_url("https://user:pass@sub.example.com/secret?token=x"),
            "https://sub.example.com/…"
        );
        assert_eq!(redact_url("not a url"), "<redacted>");
    }

    #[test]
    fn profile_list_order_is_stable_across_updated_at_changes() {
        let (dirs, root) = temp_dirs("stable-order");
        dirs.ensure_root().unwrap();
        let make = |id: &str, created_at: u64, updated_at: u64| ImportedProfile {
            id: id.into(),
            name: id.into(),
            source_kind: "url".into(),
            source_url: "https://subscription.example.com/demo".into(),
            source_format: "uri".into(),
            engine: "sing-box".into(),
            created_at,
            updated_at,
            ..Default::default()
        };
        let older = make("sub-older", 100, 10);
        let newer = make("sub-newer", 200, 20);
        save_profile(&dirs, &older).unwrap();
        save_profile(&dirs, &newer).unwrap();
        let ids = |dirs: &Dirs| -> Vec<String> {
            list_profiles(dirs)
                .unwrap()
                .into_iter()
                .map(|profile| profile.id)
                .collect()
        };
        assert_eq!(ids(&dirs), vec!["sub-newer", "sub-older"]);
        let mut touched = older.clone();
        touched.updated_at = 9_999;
        save_profile(&dirs, &touched).unwrap();
        assert_eq!(ids(&dirs), vec!["sub-newer", "sub-older"]);

        // Same creation second: id is the stable tie-breaker.
        let same_time_b = make("sub-b", 300, 1);
        let same_time_a = make("sub-a", 300, 2);
        save_profile(&dirs, &same_time_b).unwrap();
        save_profile(&dirs, &same_time_a).unwrap();
        assert_eq!(ids(&dirs), vec!["sub-a", "sub-b", "sub-newer", "sub-older"]);
        let _ = fs::remove_dir_all(root);
    }
}
