//! Drives the existing Bash deployment tool on a remote server: read-only
//! preflight, upload of scripts/ and .env, running deploy.sh, and fetching the
//! client configs it generates.

use std::collections::BTreeMap;
use std::fmt;
use std::fs;
use std::io;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

use flate2::Compression;
use flate2::write::GzEncoder;
use tar::{Builder, EntryType, Header};

pub const INSTALL_DIR: &str = "/opt/easynet";
const DEFAULT_WEB_ROOT: &str = "/var/www/html";
pub const DEFAULT_PROFILE: &str = "balanced";
pub const PROFILES: [&str; 3] = ["strict", "balanced", "compat"];
pub const CLIENT_FORMATS: [&str; 3] = ["singbox", "clash", "sub"];

#[derive(Debug)]
pub struct DeployError(pub String);

impl DeployError {
    fn new(message: impl Into<String>) -> Self {
        Self(message.into())
    }
}

impl fmt::Display for DeployError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for DeployError {}

impl From<io::Error> for DeployError {
    fn from(error: io::Error) -> Self {
        Self(error.to_string())
    }
}

pub fn valid_profile(profile: &str) -> bool {
    PROFILES.contains(&profile)
}

/// Locates the repository root (the directory holding server/deploy.sh),
/// starting at start and walking up.
pub fn find_source(start: &Path) -> Result<PathBuf, DeployError> {
    let mut dir = if start.is_absolute() {
        start.to_path_buf()
    } else {
        std::env::current_dir()?.join(start)
    };
    loop {
        let candidate = dir.join("server").join("deploy.sh");
        if let Ok(metadata) = fs::metadata(&candidate)
            && metadata.is_file()
        {
            return Ok(dir);
        }
        let Some(parent) = dir.parent() else {
            return Err(DeployError::new(
                "EasyNet source (server/deploy.sh) not found; pass --source",
            ));
        };
        if parent == dir {
            return Err(DeployError::new(
                "EasyNet source (server/deploy.sh) not found; pass --source",
            ));
        }
        dir = parent.to_path_buf();
    }
}

/// Describes the source checkout without spawning external tools. Reading
/// `.git` (when present) or VERSION directly avoids TCC prompts and works in
/// sandboxed/app-bundled environments where running `git` is undesirable.
pub fn revision(root: &Path) -> String {
    if let Ok(value) = std::env::var("EASYNET_SOURCE_REVISION") {
        let value = value.trim();
        if !value.is_empty() {
            return value.to_string();
        }
    }
    if let Ok(head) = fs::read_to_string(root.join(".git").join("HEAD")) {
        let head = head.trim();
        if let Some(reference) = head.strip_prefix("ref: ") {
            if let Ok(contents) = fs::read_to_string(root.join(".git").join(reference.trim())) {
                let hash: String = contents.trim().chars().take(7).collect();
                if !hash.is_empty() {
                    return hash;
                }
            }
        } else if head.len() >= 7 {
            return head.chars().take(7).collect();
        }
    }
    if let Ok(version) = fs::read_to_string(root.join("VERSION")) {
        let version = version.trim();
        if !version.is_empty() {
            return format!("v{version}");
        }
    }
    format!("v{}", env!("CARGO_PKG_VERSION"))
}

fn walk_bundle(
    source_root: &Path,
    dir: &Path,
    archive_prefix: &str,
    builder: &mut Builder<GzEncoder<Vec<u8>>>,
) -> Result<(), DeployError> {
    let mut entries: Vec<_> = fs::read_dir(dir)?.collect::<Result<_, _>>()?;
    entries.sort_by_key(|entry| entry.file_name());
    for entry in entries {
        let path = entry.path();
        let metadata = fs::symlink_metadata(&path)?;
        if metadata.file_type().is_symlink() {
            continue;
        }
        if !metadata.is_dir() && !metadata.is_file() {
            continue;
        }
        let relative = path
            .strip_prefix(source_root)
            .map_err(|error| DeployError::new(error.to_string()))?;
        let relative = relative.to_string_lossy().replace('\\', "/");
        let name = format!("{archive_prefix}/{relative}");
        let mut header = Header::new_gnu();
        let mode = (metadata.mode() & 0o7777) & 0o755;
        header.set_uid(0);
        header.set_gid(0);
        header.set_mode(mode);
        header
            .set_username("root")
            .map_err(|error| DeployError::new(error.to_string()))?;
        header
            .set_groupname("root")
            .map_err(|error| DeployError::new(error.to_string()))?;
        header.set_mtime(metadata.mtime().max(0) as u64);
        if metadata.is_dir() {
            header.set_entry_type(EntryType::Directory);
            header.set_size(0);
            let entry_name = format!("{name}/");
            builder.append_data(&mut header, entry_name, io::empty())?;
            walk_bundle(source_root, &path, archive_prefix, builder)?;
        } else {
            header.set_entry_type(EntryType::Regular);
            header.set_size(metadata.len());
            let mut file = fs::File::open(&path)?;
            builder.append_data(&mut header, name, &mut file)?;
        }
    }
    Ok(())
}

/// Returns a gzipped tar of root/server with archive paths "scripts/..." so
/// the remote VPS layout stays `/opt/easynet/scripts` across upgrades.
pub fn bundle(root: &Path) -> Result<Vec<u8>, DeployError> {
    let encoder = GzEncoder::new(Vec::new(), Compression::default());
    let mut builder = Builder::new(encoder);
    let server = root.join("server");
    walk_bundle(&server, &server, "scripts", &mut builder)?;
    let encoder = builder.into_inner()?;
    Ok(encoder.finish()?)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Env {
    lines: Vec<String>,
    vals: BTreeMap<String, String>,
}

fn valid_env_key(key: &str) -> bool {
    let Some(rest) = key.strip_prefix("EASYNET_") else {
        return false;
    };
    !rest.is_empty()
        && rest
            .bytes()
            .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_')
}

pub fn parse_env(data: &[u8]) -> Env {
    let mut lines = Vec::new();
    let mut vals = BTreeMap::new();
    let mut parts: Vec<&[u8]> = data.split(|&b| b == b'\n').collect();
    if matches!(data.last(), Some(b'\n')) {
        parts.pop();
    }
    if data.is_empty() {
        parts.clear();
    }
    for raw_bytes in parts {
        let raw_bytes = raw_bytes.strip_suffix(b"\r").unwrap_or(raw_bytes);
        let raw = String::from_utf8_lossy(raw_bytes).into_owned();
        lines.push(raw.clone());
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let line = line.strip_prefix("export ").unwrap_or(line);
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let key = key.trim();
        let mut value = value.trim();
        if value.len() >= 2 {
            let bytes = value.as_bytes();
            if (bytes[0] == b'"' && bytes[bytes.len() - 1] == b'"')
                || (bytes[0] == b'\'' && bytes[bytes.len() - 1] == b'\'')
            {
                value = &value[1..value.len() - 1];
            }
        }
        if valid_env_key(key) {
            vals.insert(key.to_string(), value.to_string());
        }
    }
    Env { lines, vals }
}

/// Builds the minimal environment used by guided/quick deployments.
pub fn quick_env(domain: &str, profile: &str) -> Result<Env, DeployError> {
    guided_env(domain, Some(profile))
}

pub fn guided_env(domain: &str, profile: Option<&str>) -> Result<Env, DeployError> {
    let domain = domain.trim();
    let valid_domain = !domain.is_empty()
        && domain.len() <= 253
        && domain.contains('.')
        && domain.split('.').all(|label| {
            !label.is_empty()
                && label.len() <= 63
                && !label.starts_with('-')
                && !label.ends_with('-')
                && label
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-')
        });
    if !valid_domain {
        return Err(DeployError::new(
            "请输入有效的服务器域名（例如 edge.example.com）",
        ));
    }
    if profile.is_some_and(|name| !valid_profile(name)) {
        return Err(DeployError::new(
            "profile must be compat, balanced or strict",
        ));
    }
    let mut text = format!("EASYNET_DOMAIN={domain}\n");
    if let Some(name) = profile {
        text.push_str(&format!("EASYNET_PROFILE={name}\n"));
    }
    Ok(parse_env(text.as_bytes()))
}

/// Loads an .env file. It must not be readable by group/others.
pub fn read_env(path: &Path) -> Result<Env, DeployError> {
    let metadata = fs::metadata(path)?;
    if metadata.mode() & 0o077 != 0 {
        return Err(DeployError::new(format!(
            "{} is accessible by group/others; run: chmod 600 {}",
            path.display(),
            path.display()
        )));
    }
    let data = fs::read(path)?;
    let env = parse_env(&data);
    for key in [
        "EASYNET_PROFILE",
        "EASYNET_MODULE",
        "EASYNET_SERVICE_CHOICE",
    ] {
        if matches!(
            env.get(key),
            "3" | "4" | "shadowsocks" | "wireguard" | "amneziawg"
        ) {
            return Err(DeployError::new(format!(
                "{key} 指向退役协议，请先执行 easynet migration-status 并迁移旧节点"
            )));
        }
    }
    Ok(env)
}

impl Env {
    pub fn get(&self, key: &str) -> &str {
        self.vals.get(key).map(String::as_str).unwrap_or("")
    }

    /// Sorted EASYNET_* keys (never values) for display.
    pub fn keys(&self) -> Vec<String> {
        self.vals.keys().cloned().collect()
    }

    /// Leave the server selection intact when no profile was explicitly requested.
    pub fn for_deploy(&self, requested: Option<&str>) -> Vec<u8> {
        match requested {
            Some(profile) => self.with_profile(profile),
            None => self
                .lines
                .iter()
                .map(|line| format!("{line}\n"))
                .collect::<String>()
                .into_bytes(),
        }
    }

    /// Renders the file with EASYNET_PROFILE forced to profile.
    pub fn with_profile(&self, profile: &str) -> Vec<u8> {
        let mut out = String::new();
        for raw in &self.lines {
            let line = raw.trim();
            let line = line.strip_prefix("export ").unwrap_or(line);
            if let Some((key, _)) = line.split_once('=')
                && key.trim() == "EASYNET_PROFILE"
            {
                continue;
            }
            out.push_str(raw);
            out.push('\n');
        }
        out.push_str("EASYNET_PROFILE=");
        out.push_str(profile);
        out.push('\n');
        out.into_bytes()
    }

    pub fn web_root(&self) -> String {
        let value = self.get("EASYNET_WEB_ROOT");
        if value.is_empty() {
            DEFAULT_WEB_ROOT.to_string()
        } else {
            value.to_string()
        }
    }
}

// Remote shell snippets. They run as root (see remote::as_root).

/// Replaces InstallDir/scripts with the tarball read from stdin.
pub fn upload_scripts_cmd() -> String {
    format!(
        "set -eu\nd={INSTALL_DIR}\nmkdir -p \"$d\"\nt=$(mktemp -d \"$d/.upload.XXXXXX\")\ntrap 'rm -rf \"$t\"' EXIT\ntar -xzf - -C \"$t\" --no-same-owner\ntest -f \"$t/scripts/deploy.sh\"\nrm -rf \"$d/scripts.prev\"\nif [ -d \"$d/scripts\" ]; then mv \"$d/scripts\" \"$d/scripts.prev\"; fi\nmv \"$t/scripts\" \"$d/scripts\"\nprintf '%s\\n' '{}' > \"$d/VERSION\"\nrm -rf \"$d/scripts.prev\"",
        env!("CARGO_PKG_VERSION")
    )
}

/// Writes stdin to InstallDir/.env (mode 600), keeping .env.prev.
pub fn upload_env_cmd() -> String {
    format!(
        r#"set -eu
umask 077
d={INSTALL_DIR}
mkdir -p "$d"
t=$(mktemp -d "$d/.upload.XXXXXX")
trap 'rm -rf "$t"' EXIT
cat > "$t/input"
if [ -f "$d/.env" ]; then
    cp "$d/.env" "$t/previous"
    mv "$t/previous" "$d/.env.prev"
    awk '
        function key(s) {{
            sub(/^[[:space:]]*/, "", s)
            sub(/^export[[:space:]]+/, "", s)
            if (s !~ /^EASYNET_[A-Z0-9_]+[[:space:]]*=/) return ""
            sub(/[[:space:]]*=.*/, "", s)
            return s
        }}
        FILENAME == ARGV[1] {{ k=key($0); if (k != "") supplied[k]=1; next }}
        !(key($0) in supplied) {{ print }}
    ' "$t/input" "$d/.env" > "$t/merged"
else
    : > "$t/merged"
fi
cat "$t/input" >> "$t/merged"
chmod 600 "$t/merged"
mv "$t/merged" "$d/.env""#
    )
}

/// Runs the non-interactive deployment through the server-side wrapper.
pub fn run_deploy_cmd() -> String {
    format!(
        "cd {INSTALL_DIR} && EASYNET_SUBSCRIPTION_QUIET=true bash scripts/easynet deploy </dev/null"
    )
}

/// Runs the server-side ops CLI with fixed, validated arguments.
pub fn easynet_cmd(args: &[&str]) -> String {
    let quoted: Vec<String> = args.iter().map(|arg| shell_quote(arg)).collect();
    format!(
        "cd {INSTALL_DIR} && bash scripts/easynet {}",
        quoted.join(" ")
    )
}

pub fn shell_quote(value: &str) -> String {
    format!("'{}'", value.replace('\'', "'\\''"))
}

/// Prints the named generated file, or exits 3 if it is absent.
pub fn fetch_cmd(web_root: &str, name: &str) -> String {
    let path = format!("{}/{}", web_root.trim_end_matches('/'), name);
    let quoted = shell_quote(&path);
    format!("if [ -f {quoted} ]; then cat {quoted}; else exit 3; fi")
}

/// Builds the link JSON directly from the server's shell helpers so it also
/// works on servers deployed before `show_subscription.sh --json` existed.
pub fn subscription_links_cmd() -> String {
    let script = r#"cd /opt/easynet 2>/dev/null || { echo "服务器尚未完成部署（缺少 /opt/easynet），请先部署服务器" >&2; exit 1; }
[ -f scripts/core/subscription.sh ] || { echo "服务器脚本版本过旧，请重新部署服务器后再试" >&2; exit 1; }
. scripts/core/subscription.sh >/dev/null 2>&1 || exit 1
uri="$(easynet_subscription_url sub)" || exit 1
clash="$(easynet_subscription_url clash)" || exit 1
singbox="$(easynet_subscription_url singbox)" || exit 1
jq -n --arg uri "$uri" --arg clash "$clash" --arg singbox "$singbox" '{links:[{format:"uri",url:$uri},{format:"clash",url:$clash},{format:"singbox",url:$singbox}]}'"#;
    format!("bash -c {}", shell_quote(script))
}

/// Collects read-only preflight facts as key=value lines.
pub const PREFLIGHT_CMD: &str = r#"os=$( (. /etc/os-release 2>/dev/null && echo "$ID $VERSION_ID") || echo unknown)
echo "os=$os"
echo "arch=$(uname -m)"
if [ "$(id -u)" = 0 ] || sudo -n true 2>/dev/null; then echo root=yes; else echo root=no; fi
if command -v systemctl >/dev/null 2>&1; then echo systemd=yes; else echo systemd=no; fi
echo "disk_free_mb=$(df -Pm / 2>/dev/null | awk 'NR==2{print $4}')"
echo "mem_mb=$(awk '/MemTotal/{print int($2/1024)}' /proc/meminfo 2>/dev/null)"
if [ -f /opt/easynet/scripts/deploy.sh ]; then echo installed=yes; else echo installed=no; fi"#;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finding {
    pub name: &'static str,
    pub status: &'static str,
    pub detail: String,
}

impl Finding {
    pub fn new(name: &'static str, status: &'static str, detail: String) -> Self {
        Self {
            name,
            status,
            detail,
        }
    }
}

/// Turns PreflightCmd output into findings.
pub fn evaluate(out: &[u8]) -> Vec<Finding> {
    let mut facts = BTreeMap::new();
    for line in String::from_utf8_lossy(out).lines() {
        if let Some((key, value)) = line.trim().split_once('=') {
            facts.insert(key.to_string(), value.to_string());
        }
    }
    let mut result = Vec::new();
    let add = |result: &mut Vec<Finding>, name, ok, warn_only, detail| {
        let status = if ok {
            "pass"
        } else if warn_only {
            "warn"
        } else {
            "fail"
        };
        result.push(Finding::new(name, status, detail));
    };
    let os_name = facts.get("os").cloned().unwrap_or_default();
    add(
        &mut result,
        "os",
        os_name.starts_with("ubuntu ") || os_name.starts_with("debian "),
        false,
        format!("{os_name} (need Ubuntu 22.04+/Debian 11+)"),
    );
    let arch = facts.get("arch").cloned().unwrap_or_default();
    add(
        &mut result,
        "arch",
        arch == "x86_64" || arch == "aarch64",
        false,
        arch,
    );
    add(
        &mut result,
        "root",
        facts.get("root").map(String::as_str) == Some("yes"),
        false,
        "root login or passwordless sudo".into(),
    );
    add(
        &mut result,
        "systemd",
        facts.get("systemd").map(String::as_str) == Some("yes"),
        false,
        "systemctl available".into(),
    );
    let disk_text = facts.get("disk_free_mb").cloned().unwrap_or_default();
    let disk = disk_text.trim().parse::<i64>().unwrap_or(0);
    add(
        &mut result,
        "disk",
        disk >= 1024,
        false,
        format!("{disk_text} MB free on / (need 1024)"),
    );
    let mem_text = facts.get("mem_mb").cloned().unwrap_or_default();
    let mem = mem_text.trim().parse::<i64>().unwrap_or(0);
    add(
        &mut result,
        "memory",
        mem >= 900,
        true,
        format!("{mem_text} MB (1 GB recommended)"),
    );
    let installed = facts.get("installed").cloned().unwrap_or_default();
    result.push(Finding::new(
        "installed",
        "pass",
        format!("existing EasyNet install: {installed}"),
    ));
    result
}

pub fn blocking(findings: &[Finding]) -> bool {
    findings.iter().any(|f| f.status == "fail")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Read;
    use std::os::unix::fs::PermissionsExt;
    use std::process::Command;

    #[test]
    fn retired_env_is_rejected_before_profile_override() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("legacy.env");
        fs::write(
            &file,
            "EASYNET_PROFILE=balanced\nEASYNET_SERVICE_CHOICE=4\n",
        )
        .unwrap();
        fs::set_permissions(&file, std::os::unix::fs::PermissionsExt::from_mode(0o600)).unwrap();
        assert!(
            read_env(&file)
                .err()
                .unwrap()
                .to_string()
                .contains("migration-status")
        );
    }

    #[test]
    fn parse_env_and_with_profile() {
        let src = "# comment\nexport EASYNET_DOMAIN=\"edge.example.com\"\nEASYNET_PROFILE=balanced\nOTHER=x\nEASYNET_WEB_ROOT='/srv/www'\n";
        let env = parse_env(src.as_bytes());
        assert_eq!(env.get("EASYNET_DOMAIN"), "edge.example.com");
        assert_eq!(env.web_root(), "/srv/www");
        assert_eq!(env.get("OTHER"), "");
        assert_eq!(
            env.keys().join(","),
            "EASYNET_DOMAIN,EASYNET_PROFILE,EASYNET_WEB_ROOT"
        );
        assert_eq!(env.for_deploy(None), src.as_bytes());
        let out = String::from_utf8(env.with_profile("compat")).unwrap();
        assert!(!out.contains("EASYNET_PROFILE=balanced"));
        assert!(out.ends_with("EASYNET_PROFILE=compat\n"));
        assert!(out.contains("# comment\n"));
        assert_eq!(parse_env(b"").web_root(), "/var/www/html");
    }

    #[test]
    fn read_env_requires_private_mode() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join(".env");
        fs::write(&path, b"EASYNET_DOMAIN=example.com\n").unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o644)).unwrap();
        let error = read_env(&path).unwrap_err().to_string();
        assert!(error.contains("chmod 600"), "{error}");
        fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
        read_env(&path).unwrap();
    }

    #[test]
    fn bundle_contains_scripts_with_modes() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        fs::create_dir_all(root.join("server/core")).unwrap();
        fs::write(root.join("server/deploy.sh"), b"#!/bin/bash\n").unwrap();
        fs::set_permissions(
            root.join("server/deploy.sh"),
            fs::Permissions::from_mode(0o755),
        )
        .unwrap();
        fs::write(root.join("server/core/x.sh"), b"x").unwrap();
        fs::set_permissions(
            root.join("server/core/x.sh"),
            fs::Permissions::from_mode(0o644),
        )
        .unwrap();
        fs::write(root.join(".env"), b"secret").unwrap();
        std::os::unix::fs::symlink("/etc/passwd", root.join("server/link")).unwrap();
        let data = bundle(root).unwrap();
        let decoder = flate2::read::GzDecoder::new(data.as_slice());
        let mut archive = tar::Archive::new(decoder);
        let mut got = BTreeMap::new();
        for entry in archive.entries().unwrap() {
            let mut header = entry.unwrap();
            let name = header.path().unwrap().to_string_lossy().into_owned();
            got.insert(
                name.clone(),
                (
                    header.header().mode().unwrap(),
                    header.header().uid().unwrap(),
                    header.header().gid().unwrap(),
                ),
            );
            let mut data = Vec::new();
            header.read_to_end(&mut data).unwrap();
        }
        assert_eq!(got.get("scripts/deploy.sh").unwrap().0 & 0o777, 0o755);
        assert_eq!(got.get("scripts/core/x.sh").unwrap().0 & 0o777, 0o644);
        for (name, (_, uid, gid)) in &got {
            assert!(name.starts_with("scripts/"), "unexpected entry {name}");
            assert!(!name.contains("link"));
            assert_eq!((*uid, *gid), (0, 0));
        }
    }

    #[test]
    fn find_source_walks_up() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        fs::create_dir_all(root.join("server")).unwrap();
        fs::write(root.join("server/deploy.sh"), b"").unwrap();
        fs::create_dir_all(root.join("core/src")).unwrap();
        let got = find_source(&root.join("core/src")).unwrap();
        assert_eq!(got, root);
    }

    #[test]
    fn evaluate_findings() {
        let ok = b"os=ubuntu 24.04\narch=x86_64\nroot=yes\nsystemd=yes\ndisk_free_mb=20000\nmem_mb=512\ninstalled=no\n";
        let findings = evaluate(ok);
        assert!(!blocking(&findings));
        assert!(
            findings
                .iter()
                .any(|f| f.name == "memory" && f.status == "warn")
        );
        assert!(blocking(&evaluate(
            b"os=centos 9\narch=x86_64\nroot=yes\nsystemd=yes\ndisk_free_mb=20000\nmem_mb=2048\n"
        )));
        assert!(blocking(&evaluate(
            b"os=debian 12\narch=x86_64\nroot=no\nsystemd=yes\ndisk_free_mb=20000\nmem_mb=2048\n"
        )));
    }

    #[test]
    fn upload_scripts_records_version() {
        let snippet = upload_scripts_cmd();
        assert!(snippet.contains(&format!(
            "printf '%s\\n' '{}' > \"$d/VERSION\"",
            env!("CARGO_PKG_VERSION")
        )));
    }

    #[test]
    fn snippets_parse_and_upload_locally() {
        for snippet in [
            upload_scripts_cmd(),
            upload_env_cmd(),
            run_deploy_cmd(),
            PREFLIGHT_CMD.to_string(),
            easynet_cmd(&["logs", "x'y"]),
            fetch_cmd("/var/www/it's", "singbox"),
        ] {
            let output = Command::new("sh")
                .args(["-n", "-c", &snippet])
                .output()
                .unwrap();
            assert!(
                output.status.success(),
                "sh -n failed for {snippet:?}: {:?}",
                output
            );
        }
        assert!(fetch_cmd("/var/www/html/", "singbox").contains("'/var/www/html/singbox'"));

        let temp = tempfile::tempdir().unwrap();
        let install = temp.path();
        let source = tempfile::tempdir().unwrap();
        let root = source.path();
        fs::create_dir_all(root.join("server")).unwrap();
        fs::write(root.join("server/deploy.sh"), b"v2").unwrap();
        fs::set_permissions(
            root.join("server/deploy.sh"),
            fs::Permissions::from_mode(0o755),
        )
        .unwrap();
        let data = bundle(root).unwrap();
        fs::create_dir_all(install.join("scripts/stale")).unwrap();
        fs::write(install.join(".env"), b"old").unwrap();
        fs::set_permissions(install.join(".env"), fs::Permissions::from_mode(0o600)).unwrap();

        let run = |script: String, stdin: &[u8]| {
            let script = script.replace(INSTALL_DIR, install.to_str().unwrap());
            let mut child = Command::new("sh")
                .arg("-c")
                .arg(&script)
                .stdin(std::process::Stdio::piped())
                .stdout(std::process::Stdio::piped())
                .stderr(std::process::Stdio::piped())
                .spawn()
                .unwrap();
            {
                use std::io::Write as _;
                child.stdin.as_mut().unwrap().write_all(stdin).unwrap();
            }
            child.stdin.take();
            let output = child.wait_with_output().unwrap();
            assert!(output.status.success(), "{script}: {output:?}");
        };
        run(upload_scripts_cmd().replace(" --no-same-owner", ""), &data);
        assert_eq!(fs::read(install.join("scripts/deploy.sh")).unwrap(), b"v2");
        assert!(!install.join("scripts/stale").exists());
        run(upload_env_cmd(), b"EASYNET_PROFILE=compat\n");
        assert_eq!(
            fs::metadata(install.join(".env"))
                .unwrap()
                .permissions()
                .mode()
                & 0o777,
            0o600
        );
        assert_eq!(fs::read(install.join(".env.prev")).unwrap(), b"old");
        run(
            upload_env_cmd(),
            b"EASYNET_DOMAIN=example.com\nEASYNET_PROFILE=balanced\n",
        );
        assert_eq!(
            fs::read_to_string(install.join(".env")).unwrap(),
            "old\nEASYNET_DOMAIN=example.com\nEASYNET_PROFILE=balanced\n"
        );
        for entry in fs::read_dir(install).unwrap() {
            let name = entry.unwrap().file_name().to_string_lossy().into_owned();
            assert!(!name.starts_with(".upload"), "upload temp left behind");
        }
    }

    #[test]
    fn quick_env_validates_domain_and_profile() {
        assert_eq!(
            guided_env("edge.example.com", None).unwrap().keys(),
            ["EASYNET_DOMAIN"]
        );
        let env = quick_env("edge.example.com", "balanced").unwrap();
        assert_eq!(env.get("EASYNET_DOMAIN"), "edge.example.com");
        assert_eq!(env.get("EASYNET_PROFILE"), "balanced");
        assert!(quick_env("", "balanced").is_err());
        assert!(quick_env("bad domain", "balanced").is_err());
        assert!(quick_env("vpn", "balanced").is_err());
        assert!(quick_env("-bad.example.com", "balanced").is_err());
        assert!(quick_env("bad..example.com", "balanced").is_err());
        assert!(quick_env("edge.example.com.", "balanced").is_err());
        assert!(quick_env("edge.example.com", "nope").is_err());
    }

    #[test]
    fn revision_prefers_git_hash_then_version_without_spawning_git() {
        let temp = tempfile::tempdir().unwrap();
        fs::write(temp.path().join("VERSION"), "1.2.3\n").unwrap();
        assert_eq!(revision(temp.path()), "v1.2.3");
        let git = temp.path().join(".git");
        fs::create_dir_all(git.join("refs/heads")).unwrap();
        fs::write(git.join("HEAD"), "ref: refs/heads/main\n").unwrap();
        fs::write(git.join("refs/heads/main"), "abcdef1234567890\n").unwrap();
        assert_eq!(revision(temp.path()), "abcdef1");
        fs::write(git.join("HEAD"), "1234567890abcdef\n").unwrap();
        assert_eq!(revision(temp.path()), "1234567");
    }
}
