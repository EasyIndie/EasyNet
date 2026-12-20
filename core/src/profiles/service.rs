//! Subscription import/refresh/selection service on top of the profile store.

use std::fs;
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::json;
use sha2::{Digest, Sha256};

use crate::engine;

use super::fetch::{self, FetchOutcome};
use super::parse::{self, ENGINE_SINGBOX};
use super::{
    ImportedProfile, ProfileError, ProfileFile, ProfileNode, QrMatrix, RefreshState,
    SubscriptionLink, load_profile, qr_matrix, read_profile_file, save_profile, write_profile_file,
};
use crate::state::Dirs;

pub fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or(0)
}

pub fn profile_id_for_url(url: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(url.trim().as_bytes());
    let digest = hasher.finalize();
    let hex: String = digest
        .iter()
        .take(8)
        .map(|byte| format!("{byte:02x}"))
        .collect();
    format!("sub-{}", &hex[..12])
}

fn default_profile_name(url: &str) -> String {
    url::Url::parse(url.trim())
        .ok()
        .and_then(|parsed| parsed.host_str().map(str::to_string))
        .filter(|host| !host.is_empty())
        .map(|host| format!("订阅 · {host}"))
        .unwrap_or_else(|| "订阅".to_string())
}

fn parse_bytes(body: &[u8]) -> Result<String, ProfileError> {
    String::from_utf8(body.to_vec())
        .map_err(|_| ProfileError::InvalidData("订阅内容不是有效的 UTF-8 文本".into()))
}

fn parsed_summary(parsed: &parse::ParsedProfile) -> serde_json::Value {
    json!({
        "format": parsed.format,
        "engine": parsed.engine,
        "nodes": parsed.nodes,
        "warnings": parsed.warnings,
        "selected_node_id": parsed.selected_node_id,
    })
}

fn render_profile_config(parsed: &parse::ParsedProfile) -> Result<Vec<u8>, ProfileError> {
    let base = serde_json::to_vec(&parsed.config)?;
    engine::prepare_imported_tun(&base)
        .map_err(|error| ProfileError::InvalidData(format!("配置校验失败：{error}")))
}

fn write_parsed_state(
    dirs: &Dirs,
    id: &str,
    raw: &[u8],
    parsed: &parse::ParsedProfile,
) -> Result<(), ProfileError> {
    write_profile_file(dirs, id, ProfileFile::Raw, raw)?;
    let parsed_json = serde_json::to_vec_pretty(&parsed_summary(parsed))?;
    write_profile_file(dirs, id, ProfileFile::Parsed, &parsed_json)?;
    let rendered = render_profile_config(parsed)?;
    write_profile_file(dirs, id, ProfileFile::RenderedSingBox, &rendered)?;
    Ok(())
}

pub fn import_url(
    dirs: &Dirs,
    url: &str,
    name: Option<&str>,
) -> Result<ImportedProfile, ProfileError> {
    #[cfg(test)]
    let resolved = fetch::resolve_subscription_url_test(url)?;
    #[cfg(not(test))]
    let resolved = fetch::resolve_subscription_url(url)?;
    let url = resolved.as_str();
    #[cfg(test)]
    let fetched = fetch::fetch_subscription_test(url)?;
    #[cfg(not(test))]
    let fetched = fetch::fetch_subscription(url)?;
    let raw = parse_bytes(&fetched.body)?;
    let parsed = parse::parse_source(&raw, None)?;
    let id = profile_id_for_url(url);
    let existing = load_profile(dirs, &id)?;
    let now = now_unix();
    let profile = ImportedProfile {
        id: id.clone(),
        name: name
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(str::to_string)
            .or_else(|| existing.as_ref().map(|item| item.name.clone()))
            .unwrap_or_else(|| default_profile_name(url)),
        source_kind: "url".into(),
        source_url: url.to_string(),
        source_format: parsed.format.clone(),
        engine: parsed.engine.clone(),
        created_at: existing.as_ref().map(|item| item.created_at).unwrap_or(now),
        updated_at: now,
        last_refresh: RefreshState {
            unix: now,
            etag: fetched.etag,
            last_modified: fetched.last_modified,
            error: String::new(),
        },
        nodes: parsed.nodes.clone(),
        selected_node_id: parsed.selected_node_id.clone(),
        warnings: parsed.warnings.clone(),
        error: String::new(),
    };
    write_parsed_state(dirs, &id, &fetched.body, &parsed)?;
    save_profile(dirs, &profile)?;
    Ok(profile)
}

pub fn refresh_profile(dirs: &Dirs, id: &str) -> Result<ImportedProfile, ProfileError> {
    let mut profile = load_profile(dirs, id)?
        .ok_or_else(|| ProfileError::InvalidData(format!("找不到已导入的订阅：{id}")))?;
    let now = now_unix();
    #[cfg(test)]
    let outcome = fetch::fetch_subscription_conditional_test(
        &profile.source_url,
        &profile.last_refresh.etag,
        &profile.last_refresh.last_modified,
    );
    #[cfg(not(test))]
    let outcome = fetch::fetch_subscription_conditional(
        &profile.source_url,
        &profile.last_refresh.etag,
        &profile.last_refresh.last_modified,
    );
    let fetched = match outcome {
        Ok(FetchOutcome::Fetched(fetched)) => fetched,
        Ok(FetchOutcome::NotModified {
            etag,
            last_modified,
        }) => {
            profile.updated_at = now;
            profile.last_refresh.unix = now;
            if !etag.trim().is_empty() {
                profile.last_refresh.etag = etag;
            }
            if !last_modified.trim().is_empty() {
                profile.last_refresh.last_modified = last_modified;
            }
            profile.last_refresh.error.clear();
            profile.error.clear();
            save_profile(dirs, &profile)?;
            return Ok(profile);
        }
        Err(error) => {
            profile.error = error.to_string();
            profile.last_refresh.unix = now;
            profile.last_refresh.error = profile.error.clone();
            let _ = save_profile(dirs, &profile);
            return Err(error);
        }
    };
    let raw = match parse_bytes(&fetched.body) {
        Ok(raw) => raw,
        Err(error) => {
            profile.error = error.to_string();
            profile.last_refresh.unix = now;
            profile.last_refresh.error = profile.error.clone();
            let _ = save_profile(dirs, &profile);
            return Err(error);
        }
    };
    let parsed = match parse::parse_source(&raw, Some(&profile.selected_node_id)) {
        Ok(parsed) => parsed,
        Err(error) => {
            profile.error = error.to_string();
            profile.last_refresh.unix = now;
            profile.last_refresh.error = profile.error.clone();
            let _ = save_profile(dirs, &profile);
            return Err(error);
        }
    };
    let written = write_parsed_state(dirs, id, &fetched.body, &parsed);
    if let Err(error) = written {
        profile.error = error.to_string();
        profile.last_refresh.unix = now;
        profile.last_refresh.error = profile.error.clone();
        let _ = save_profile(dirs, &profile);
        return Err(error);
    }
    profile.source_format = parsed.format.clone();
    profile.engine = parsed.engine.clone();
    profile.updated_at = now;
    profile.last_refresh = RefreshState {
        unix: now,
        etag: fetched.etag,
        last_modified: fetched.last_modified,
        error: String::new(),
    };
    profile.nodes = parsed.nodes.clone();
    profile.selected_node_id = parsed.selected_node_id.clone();
    profile.warnings = parsed.warnings.clone();
    profile.error = String::new();
    save_profile(dirs, &profile)?;
    Ok(profile)
}

pub fn select_node(dirs: &Dirs, id: &str, node_id: &str) -> Result<ImportedProfile, ProfileError> {
    let mut profile = load_profile(dirs, id)?
        .ok_or_else(|| ProfileError::InvalidData(format!("找不到已导入的订阅：{id}")))?;
    if !profile
        .nodes
        .iter()
        .any(|node| node.id == node_id && node.supported)
    {
        return Err(ProfileError::InvalidData(format!(
            "节点不存在或当前引擎不支持：{node_id}"
        )));
    }
    let raw = read_profile_file(dirs, id, ProfileFile::Raw)?
        .ok_or_else(|| ProfileError::InvalidData("订阅原始内容缺失，请刷新订阅".into()))?;
    let raw = parse_bytes(&raw)?;
    let parsed = parse::parse_source(&raw, Some(node_id))?;
    write_parsed_state(dirs, id, raw.as_bytes(), &parsed)?;
    profile.source_format = parsed.format.clone();
    profile.engine = parsed.engine.clone();
    profile.nodes = parsed.nodes.clone();
    profile.selected_node_id = parsed.selected_node_id.clone();
    profile.warnings = parsed.warnings.clone();
    profile.updated_at = now_unix();
    profile.error = String::new();
    save_profile(dirs, &profile)?;
    Ok(profile)
}

pub fn export_link(dirs: &Dirs, id: &str) -> Result<SubscriptionLink, ProfileError> {
    let profile = load_profile(dirs, id)?
        .ok_or_else(|| ProfileError::InvalidData(format!("找不到已导入的订阅：{id}")))?;
    if !profile.source_url.starts_with("http://") && !profile.source_url.starts_with("https://") {
        return Err(ProfileError::InvalidData(
            "当前配置没有可导出的订阅链接".into(),
        ));
    }
    let qr: QrMatrix = qr_matrix(&profile.source_url)?;
    Ok(SubscriptionLink {
        format: "source".into(),
        url: profile.source_url.clone(),
        qr_payload: profile.source_url,
        qr,
    })
}

pub fn rendered_config(dirs: &Dirs, id: &str) -> Result<String, ProfileError> {
    let profile = load_profile(dirs, id)?
        .ok_or_else(|| ProfileError::InvalidData(format!("找不到已导入的订阅：{id}")))?;
    if profile.engine != ENGINE_SINGBOX {
        return Err(ProfileError::InvalidData(format!(
            "当前平台暂不支持引擎：{}",
            profile.engine
        )));
    }
    // Always re-parse raw + re-run the sanitizer/prepare pipeline so profiles
    // rendered by older app versions cannot bypass the current security policy.
    let data = read_profile_file(dirs, id, ProfileFile::Raw)?
        .ok_or_else(|| ProfileError::InvalidData("订阅原始内容缺失，请刷新订阅".into()))?;
    let raw = String::from_utf8(data)
        .map_err(|_| ProfileError::InvalidData("订阅内容不是有效的 UTF-8 文本".into()))?;
    let parsed = parse::parse_source(&raw, Some(&profile.selected_node_id))?;
    let base = serde_json::to_vec(&parsed.config)?;
    let rendered = engine::prepare_imported_tun(&base)
        .map_err(|error| ProfileError::InvalidData(format!("配置校验失败：{error}")))?;
    String::from_utf8(rendered)
        .map_err(|_| ProfileError::InvalidData("生成的配置不是有效 UTF-8".into()))
}

pub fn remove_profile(dirs: &Dirs, id: &str) -> Result<bool, ProfileError> {
    super::delete_profile(dirs, id)
}

pub fn skipped_nodes(profile: &ImportedProfile) -> Vec<ProfileNode> {
    profile
        .nodes
        .iter()
        .filter(|node| !node.supported)
        .cloned()
        .collect()
}

#[allow(dead_code)]
pub fn profile_directory_exists(dirs: &Dirs, id: &str) -> bool {
    super::profile_dir(dirs, id)
        .map(|path| {
            fs::metadata(path)
                .map(|meta| meta.is_dir())
                .unwrap_or(false)
        })
        .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;
    use base64::Engine as _;
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::os::unix::fs::PermissionsExt;
    use std::sync::{Arc, Mutex};
    use std::thread;

    fn temp_dirs(name: &str) -> (Dirs, std::path::PathBuf) {
        let root = std::env::temp_dir().join(format!(
            "easynet-profiles-service-{name}-{}-{}",
            std::process::id(),
            now_unix()
        ));
        fs::create_dir_all(&root).unwrap();
        fs::set_permissions(&root, fs::Permissions::from_mode(0o700)).unwrap();
        let dirs = Dirs::resolve(Some(root.to_str().unwrap())).unwrap();
        (dirs, root)
    }

    fn serve(
        body: Arc<Mutex<String>>,
        status: Arc<Mutex<u16>>,
    ) -> (String, thread::JoinHandle<()>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let handle = thread::spawn(move || {
            for _ in 0..4 {
                let Ok((mut stream, _)) = listener.accept() else {
                    break;
                };
                let mut request = [0u8; 2048];
                let _ = stream.read(&mut request);
                let body = body.lock().unwrap().clone();
                let status = *status.lock().unwrap();
                let reason = if status == 200 { "OK" } else { "Error" };
                let header = format!(
                    "HTTP/1.1 {status} {reason}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                let _ = stream.write_all(header.as_bytes());
                let _ = stream.write_all(body.as_bytes());
            }
        });
        (format!("http://{addr}/sub?token=secret"), handle)
    }

    #[test]
    fn import_refresh_select_export_delete_roundtrip() {
        let (dirs, root) = temp_dirs("roundtrip");
        dirs.ensure_root().unwrap();
        let uri = "hysteria2://pass@edge.example.com:8443?sni=example.com#Hy2\nss://2022-blake3-aes-128-gcm:AAAAAAAAAAAAAAAAAAAAAA%3D%3D@edge.example.com:8388#SS2022\n";
        let body = Arc::new(Mutex::new(uri.to_string()));
        let status = Arc::new(Mutex::new(200u16));
        let (url, server) = serve(Arc::clone(&body), Arc::clone(&status));

        let wrapped = format!(
            "sub://{}",
            base64::engine::general_purpose::STANDARD.encode(&url)
        );
        let profile = import_url(&dirs, &wrapped, Some("My Sub")).unwrap();
        assert_eq!(profile.source_url, url);
        assert_eq!(profile.name, "My Sub");
        assert!(profile.id.starts_with("sub-"));
        assert_eq!(profile.source_format, "uri");
        assert_eq!(profile.selected_node_id, "Hy2");
        assert_eq!(profile.nodes.iter().filter(|n| n.supported).count(), 2);
        assert_eq!(profile.nodes.iter().filter(|n| !n.supported).count(), 0);
        let rendered = rendered_config(&dirs, &profile.id).unwrap();
        let config: serde_json::Value = serde_json::from_str(&rendered).unwrap();
        assert!(
            config["inbounds"]
                .as_array()
                .unwrap()
                .iter()
                .any(|i| i["type"] == "tun" && i["tag"] == "easynet-tun-in")
        );
        assert_eq!(config["outbounds"][0]["default"], "Hy2");

        let meta_path =
            super::super::profile_file_path(&dirs, &profile.id, ProfileFile::Meta).unwrap();
        assert_eq!(
            fs::metadata(&meta_path).unwrap().permissions().mode() & 0o777,
            0o600
        );
        assert_eq!(
            fs::metadata(&meta_path).unwrap().permissions().mode() & 0o777,
            0o600
        );

        let selected = select_node(&dirs, &profile.id, "SS2022").unwrap();
        assert_eq!(selected.selected_node_id, "SS2022");
        let rendered = rendered_config(&dirs, &profile.id).unwrap();
        let config: serde_json::Value = serde_json::from_str(&rendered).unwrap();
        assert_eq!(config["outbounds"][0]["default"], "SS2022");

        let exported = export_link(&dirs, &profile.id).unwrap();
        assert_eq!(exported.url, url);
        assert!(!exported.qr.lines.is_empty());
        assert!(
            rendered_config(&dirs, &profile.id)
                .unwrap()
                .contains("SS2022")
        );

        *status.lock().unwrap() = 500;
        assert!(refresh_profile(&dirs, &profile.id).is_err());
        let failed = load_profile(&dirs, &profile.id).unwrap().unwrap();
        assert!(!failed.error.is_empty());
        assert_eq!(failed.selected_node_id, "SS2022");
        assert!(rendered_config(&dirs, &profile.id).is_ok());

        *status.lock().unwrap() = 200;
        *body.lock().unwrap() =
            "hysteria2://new@edge.example.com:8443?sni=example.com#Hy2\n".to_string();
        let refreshed = refresh_profile(&dirs, &profile.id).unwrap();
        assert_eq!(refreshed.nodes.iter().filter(|n| n.supported).count(), 1);
        assert_eq!(refreshed.selected_node_id, "Hy2");

        assert!(remove_profile(&dirs, &profile.id).unwrap());
        assert!(load_profile(&dirs, &profile.id).unwrap().is_none());
        let _ = fs::remove_dir_all(root);
        drop(server);
    }

    #[test]
    fn rejects_unsupported_or_unsafe_only_subscriptions() {
        let (dirs, root) = temp_dirs("reject");
        dirs.ensure_root().unwrap();
        assert!(fetch::validate_subscription_url("file:///etc/passwd").is_err());
        let profile =
            parse::parse_source("ss://aes-128-cfb:pass@edge.example.com:8388#Legacy", None);
        assert!(profile.is_err());
        let _ = fs::remove_dir_all(root);
    }
}
