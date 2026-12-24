//! Commands shared by the controller and application bridge.
use crate::deploy;
use serde_json::{Value, json};

/// Render the fixed UDP port of the managed endpoint, independent of optional
/// firewall hopping rules. Never downgrade TLS to accommodate an imported node.
pub fn hysteria_yaml(input: &[u8]) -> Result<String, String> {
    let profile: Value = serde_json::from_slice(input).map_err(|_| "invalid sing-box profile")?;
    let mut nodes = profile["outbounds"]
        .as_array()
        .ok_or("missing outbounds")?
        .iter()
        .filter(|v| v["type"] == "hysteria2");
    let n = nodes.next().ok_or("missing hysteria2 outbound")?;
    if nodes.next().is_some() {
        return Err("ambiguous hysteria2 outbound".into());
    }
    let field = |v: &Value| {
        v.as_str()
            .filter(|s| !s.is_empty() && !s.chars().any(char::is_control))
            .map(str::to_owned)
            .ok_or("invalid hysteria2 field")
    };
    let host = field(&n["server"])?;
    let host = if host.parse::<std::net::Ipv6Addr>().is_ok() {
        format!("[{host}]")
    } else if host
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || b".-".contains(&b))
    {
        host
    } else {
        return Err("invalid server".into());
    };
    let port = n["server_port"]
        .as_u64()
        .filter(|p| (1..=65535).contains(p))
        .ok_or("invalid port")?;
    if n["tls"]["enabled"] != true
        || !(n["tls"]["insecure"].is_null() || n["tls"]["insecure"] == false)
    {
        return Err("secure TLS required".into());
    }
    let mut config = json!({
        "server": format!("{host}:{port}"),
        "auth": field(&n["password"])?,
        "tls": {"sni": field(&n["tls"]["server_name"])?, "insecure": false},
        "socks5": {"listen": "127.0.0.1:1080"}
    });
    if !n["obfs"].is_null() {
        if n["obfs"]["type"] != "salamander" {
            return Err("unsupported obfuscation".into());
        }
        config["obfs"] =
            json!({"type":"salamander","salamander":{"password":field(&n["obfs"]["password"])?}});
    }
    serde_yaml::to_string(&config).map_err(|_| "YAML serialization failed".into())
}

pub fn upgrade_command(tag: &str, sha: &str) -> Result<String, String> {
    let version = tag.strip_prefix('v').unwrap_or(tag);
    if tag.len() > 32
        || version.split('.').count() != 3
        || !version
            .split('.')
            .all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()))
        || sha.len() != 64
        || !sha.bytes().all(|b| b.is_ascii_hexdigit())
    {
        return Err("expected an exact release tag and 64-digit SHA-256".into());
    }
    let install = deploy::INSTALL_DIR;
    let sha = sha.to_ascii_lowercase();
    // This script is sent by the client and executed on the server, so it
    // works even when the currently installed easynet script predates the
    // rollback support. It snapshots the install tree, runs the pinned
    // release installer, verifies version/config/services, and restores the
    // snapshot if any step fails.
    let script = format!(
        r#"set -eu
trap '' PIPE
project="{install}"
backup_root="/root/.easynet/upgrade-rollback"
backup=""
tmp_dir=""
install_pid=""
snapshot_ready=0
finished=0
failed=""

stop_install() {{
  if [ -n "$install_pid" ] && kill -0 "$install_pid" 2>/dev/null; then
    kill -TERM -- "-$install_pid" 2>/dev/null || kill -TERM "$install_pid" 2>/dev/null || true
    tries=0
    while kill -0 "$install_pid" 2>/dev/null && [ "$tries" -lt 20 ]; do
      sleep 0.1
      tries=$((tries + 1))
    done
    kill -KILL -- "-$install_pid" 2>/dev/null || kill -KILL "$install_pid" 2>/dev/null || true
  fi
  install_pid=""
}}

rollback() {{
  trap '' HUP INT TERM
  if [ "$finished" = 1 ]; then return 0; fi
  finished=1
  stop_install
  echo "升级失败（$1），回滚到升级前快照 ..." >&2 || true
  if rm -rf "$project" && cp -a "$backup" "$project"; then
    bash "$project/scripts/easynet" restart all >/dev/null 2>&1 || true
    after="$(cat "$project/VERSION" 2>/dev/null || printf 'unknown')"
    echo "已回滚: $after" || true
    rm -rf "$backup"
    backup=""
  else
    echo "自动回滚失败，升级前快照保留在: $backup" >&2 || true
  fi
}}

on_exit() {{
  status=$?
  trap '' HUP INT TERM
  if [ "$status" -ne 0 ] && [ "$finished" = 0 ]; then
    stop_install
    if [ "$snapshot_ready" = 1 ]; then
      rollback interrupted
    elif [ -n "$backup" ]; then
      rm -rf "$backup"
      backup=""
    fi
    finished=1
  fi
  if [ -n "$tmp_dir" ]; then rm -rf "$tmp_dir"; fi
}}

trap on_exit EXIT
trap 'exit 129' HUP
trap 'exit 130' INT
trap 'exit 143' TERM

mkdir -p "$backup_root"
backup="$backup_root/$(date +%Y%m%d-%H%M%S)-$$"
if ! cp -a "$project" "$backup"; then
  rm -rf "$backup"
  backup=""
  finished=1
  exit 1
fi
snapshot_ready=1
env_before=""
if [ -f "$project/.env" ]; then env_before="$(sha256sum "$project/.env" | awk '{{print $1}}')"; fi
tmp_dir="$(mktemp -d)"
cp "$project/scripts/install.sh" "$tmp_dir/install.sh"
failed=""
if command -v setsid >/dev/null 2>&1; then
  EASYNET_VERSION="{tag}" EASYNET_INSTALL_ONLY=true EASYNET_SKIP_SHA256=false EASYNET_TARBALL_SHA256="{sha}" setsid bash "$tmp_dir/install.sh" &
else
  EASYNET_VERSION="{tag}" EASYNET_INSTALL_ONLY=true EASYNET_SKIP_SHA256=false EASYNET_TARBALL_SHA256="{sha}" bash "$tmp_dir/install.sh" &
fi
install_pid=$!
if ! wait "$install_pid"; then failed="install"; fi
install_pid=""
rm -rf "$tmp_dir"
tmp_dir=""
after="$(cat "$project/VERSION" 2>/dev/null || printf 'unknown')"
if [ -z "$failed" ] && [ "$after" != "{tag}" ]; then failed="version_mismatch"; fi
if [ -z "$failed" ] && [ -n "$env_before" ] && [ ! -f "$project/.env" ]; then
    failed="env_missing"
elif [ -z "$failed" ] && [ -f "$project/.env" ]; then
  env_after="$(sha256sum "$project/.env" | awk '{{print $1}}')"
  [ "$env_after" = "$env_before" ] || failed="env_changed"
fi
if [ -z "$failed" ]; then bash "$project/scripts/easynet" restart all >/dev/null 2>&1 || failed="restart_failed"; fi
if [ -z "$failed" ]; then
  for unit in xray.service hysteria-server.service shadowsocks-rust-server.service awg-quick@wg0.service nginx.service fail2ban.service; do
    if [ "$(systemctl show -p LoadState --value "$unit" 2>/dev/null || true)" = "loaded" ] && [ "$(systemctl is-active "$unit" 2>/dev/null || true)" != "active" ]; then
      failed="service_inactive:$unit"
      break
    fi
  done
fi
if [ -n "$failed" ]; then
  rollback "$failed"
  finished=1
  trap - EXIT HUP INT TERM
  exit 1
fi
finished=1
trap '' HUP INT TERM
rm -rf "$backup"
backup=""
trap - EXIT HUP INT TERM
echo "升级完成: {tag}" || true
bash "$project/scripts/easynet" status || true
"#
    );
    Ok(script)
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServerTraffic {
    pub interface: String,
    pub rx_bytes: u64,
    pub tx_bytes: u64,
    pub uptime_seconds: u64,
}

pub fn parse_shell_traffic(text: &str) -> Result<ServerTraffic, String> {
    let mut interface = String::new();
    let mut rx_bytes = None;
    let mut tx_bytes = None;
    let mut uptime_seconds = None;
    for line in text.lines() {
        let Some((key, value)) = line.trim().split_once('=') else {
            continue;
        };
        let value = value.trim();
        match key.trim() {
            "interface" => interface = value.to_string(),
            "rx_bytes" => rx_bytes = value.parse::<u64>().ok(),
            "tx_bytes" => tx_bytes = value.parse::<u64>().ok(),
            "uptime_seconds" => uptime_seconds = value.parse::<u64>().ok(),
            _ => {}
        }
    }
    if interface.is_empty()
        || !interface
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'_' || b == b'-')
    {
        return Err("invalid traffic interface".into());
    }
    Ok(ServerTraffic {
        interface,
        rx_bytes: rx_bytes.ok_or_else(|| "missing rx_bytes".to_string())?,
        tx_bytes: tx_bytes.ok_or_else(|| "missing tx_bytes".to_string())?,
        uptime_seconds: uptime_seconds.unwrap_or(0),
    })
}

/// SSH callers buffer until EOF, so never use the server's interactive logs command.
/// None selects the core journal; the app defaults to the deployment log instead.
pub fn log_snapshot(service: Option<&str>) -> Result<String, String> {
    let Some(name) = service else {
        return Ok("journalctl -u xray.service -u hysteria-server.service -u shadowsocks-rust-server.service -u awg-quick@wg0.service -u nginx.service -u fail2ban.service -n 40 --no-pager".into());
    };
    let unit = match name {
        "deploy" | "deploy-log" => return Ok("tail -n 120 /root/.easynet/logs/latest.log".into()),
        "xray" | "reality" | "xray-reality" => "xray.service",
        "hysteria2" | "hysteria" | "hy2" => "hysteria-server.service",
        "shadowsocks" | "ss" | "ss2022" => "shadowsocks-rust-server.service",
        "wireguard" | "wg" | "amneziawg" | "awg" => "awg-quick@wg0.service",
        "nginx" | "edge" => "nginx.service",
        "fail2ban" | "f2b" => "fail2ban.service",
        "singbox" | "sing-box" | "client" => "easynet-singbox.service",
        _ if !name.is_empty()
            && name.len() <= 64
            && !name.starts_with('-')
            && name
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'@' | b'.' | b'_' | b'-')) =>
        {
            name
        }
        _ => return Err(format!("invalid service name {name:?}")),
    };
    Ok(format!(
        "journalctl -u {} -n 120 --no-pager",
        crate::remote::quote(unit)
    ))
}

/// Omit complete lines instead of attempting to preserve parts of credentials.
pub fn redact_logs(text: &str) -> String {
    let mut private = false;
    let mut lines = Vec::new();
    for line in text.lines() {
        let lower = line.to_ascii_lowercase();
        if lower.contains("-----begin") {
            private = true;
        }
        if private
            || [
                "://",
                "password",
                "passwd",
                "token",
                "authorization",
                "cookie",
                "secret",
                "credential",
                "private",
                "api_key",
                "api-key",
                "apikey",
                "uuid",
                "psk",
                "subscription",
                "/sub/",
                "/s/",
                "auth=",
                "auth:",
                "密钥",
                "密码",
                "订阅",
                "前缀",
            ]
            .iter()
            .any(|s| lower.contains(s))
        {
            lines.push("[redacted]");
        } else {
            lines.push(line)
        }
        if lower.contains("-----end") {
            private = false;
        }
    }
    let mut output = lines.join("\n");
    if text.ends_with('\n') {
        output.push('\n')
    }
    output
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn secure_yaml() {
        let mut p = json!({"outbounds":[{"type":"hysteria2","server":"::1","server_port":443,"password":"a: b","tls":{"enabled":true,"server_name":"example.com"},"obfs":{"type":"salamander","password":"example"}}]});
        let out = hysteria_yaml(&serde_json::to_vec(&p).unwrap()).unwrap();
        let y: Value = serde_yaml::from_str(&out).unwrap();
        assert_eq!(y["server"], "[::1]:443");
        assert_eq!(y["auth"], "a: b");
        assert_eq!(y["obfs"]["salamander"]["password"], "example");
        p["outbounds"][0]["tls"]["insecure"] = json!(true);
        assert!(hysteria_yaml(&serde_json::to_vec(&p).unwrap()).is_err());
    }
    #[cfg(unix)]
    #[test]
    fn upgrade_script_rolls_back_when_interrupted() {
        use std::time::{Duration, Instant};
        use std::{
            fs,
            process::{Command, Stdio},
        };
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let project = root.join("project");
        let backups = root.join("backups");
        fs::create_dir_all(project.join("scripts")).unwrap();
        let restart = root.join("restart.log");
        fs::write(
            project.join("scripts/easynet"),
            format!(
                "#!/bin/sh\nif [ \"$1\" = restart ]; then echo restart > \"{}\"; fi\n",
                restart.display()
            ),
        )
        .unwrap();
        let started = root.join("install.started");
        fs::write(
            project.join("scripts/install.sh"),
            format!(
                r#"#!/bin/sh
echo partial > "$TARGET/VERSION"
echo broken > "$TARGET/.env"
echo started > "{}"
exec sleep 30
"#,
                started.display()
            ),
        )
        .unwrap();
        #[cfg(target_os = "macos")]
        {
            use std::os::unix::fs::PermissionsExt;
            let checksum = root.join("sha256sum");
            fs::write(&checksum, "#!/bin/sh\nexec /usr/bin/shasum -a 256 \"$@\"\n").unwrap();
            fs::set_permissions(checksum, fs::Permissions::from_mode(0o755)).unwrap();
        }
        fs::write(project.join("VERSION"), "old").unwrap();
        fs::write(project.join(".env"), "original").unwrap();
        let script = upgrade_command("1.2.3", &"a".repeat(64))
            .unwrap()
            .replace(deploy::INSTALL_DIR, project.to_str().unwrap())
            .replace("/root/.easynet/upgrade-rollback", backups.to_str().unwrap());
        let child = Command::new("sh")
            .arg("-c")
            .arg(&script)
            .env(
                "PATH",
                format!("{}:{}", root.display(), std::env::var("PATH").unwrap()),
            )
            .env("TARGET", &project)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let deadline = Instant::now() + Duration::from_secs(5);
        while !started.exists() && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(25));
        }
        assert!(started.exists(), "install did not start");
        assert_eq!(
            fs::read_to_string(project.join("VERSION")).unwrap(),
            "partial\n"
        );
        assert!(
            Command::new("/bin/kill")
                .args(["-HUP", &child.id().to_string()])
                .status()
                .unwrap()
                .success()
        );
        let output = child.wait_with_output().unwrap();
        let combined = format!(
            "status={:?}\nstdout={}\nstderr={}",
            output.status,
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        assert!(!output.status.success(), "{combined}");
        assert_eq!(
            fs::read_to_string(project.join("VERSION")).unwrap(),
            "old",
            "{combined}"
        );
        assert_eq!(
            fs::read_to_string(project.join(".env")).unwrap(),
            "original",
            "{combined}"
        );
        assert!(restart.exists(), "{combined}");
        assert!(combined.contains("已回滚"), "{combined}");
        assert!(!backups.exists() || fs::read_dir(&backups).unwrap().next().is_none());
    }

    #[cfg(unix)]
    #[test]
    fn upgrade_runs_in_sh_and_restores_snapshot_on_failure() {
        use std::{fs, os::unix::fs::PermissionsExt, process::Command};
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let project = root.join("project");
        fs::create_dir_all(project.join("scripts")).unwrap();
        fs::write(project.join("scripts/easynet"), "exit 0").unwrap();
        fs::write(
            project.join("scripts/install.sh"),
            r#"
echo "$EASYNET_VERSION" > "$TARGET/VERSION"
case "$FAULT" in
  install) exit 1 ;;
  missing) rm "$TARGET/.env" ;;
  changed) echo changed > "$TARGET/.env" ;;
  version) echo unexpected > "$TARGET/VERSION" ;;
esac
"#,
        )
        .unwrap();
        // macOS runners ship shasum instead of GNU sha256sum.
        #[cfg(target_os = "macos")]
        {
            let checksum = root.join("sha256sum");
            fs::write(&checksum, "#!/bin/sh\nexec /usr/bin/shasum -a 256 \"$@\"\n").unwrap();
            fs::set_permissions(checksum, fs::Permissions::from_mode(0o755)).unwrap();
        }
        let mock = root.join("systemctl");
        fs::write(
            &mock,
            r#"#!/bin/sh
if [ "$1" = show ]; then echo loaded
elif [ "$FAULT" = inactive ]; then echo inactive
else echo active
fi
"#,
        )
        .unwrap();
        fs::set_permissions(mock, fs::Permissions::from_mode(0o755)).unwrap();
        let script = upgrade_command("1.2.3", &"a".repeat(64))
            .unwrap()
            .replace(deploy::INSTALL_DIR, project.to_str().unwrap())
            .replace(
                "/root/.easynet/upgrade-rollback",
                root.join("backups").to_str().unwrap(),
            );
        assert!(script.contains(&format!("project=\"{}\"", project.display())));
        for fault in ["", "missing", "changed", "version", "inactive", "install"] {
            fs::write(project.join("VERSION"), "old").unwrap();
            fs::write(project.join(".env"), "original").unwrap();
            let result = Command::new("sh")
                .arg("-c")
                .arg(&script)
                .env(
                    "PATH",
                    format!("{}:{}", root.display(), std::env::var("PATH").unwrap()),
                )
                .env("TARGET", &project)
                .env("FAULT", fault)
                .env_remove("tag")
                .output()
                .unwrap();
            assert_eq!(
                result.status.success(),
                fault.is_empty(),
                "{fault}: {result:?}"
            );
            let message = if fault.is_empty() {
                "升级完成: 1.2.3"
            } else {
                "已回滚: old"
            };
            assert!(
                String::from_utf8_lossy(&result.stdout).contains(message),
                "{result:?}"
            );
            assert_eq!(
                fs::read_to_string(project.join("VERSION")).unwrap().trim(),
                if fault.is_empty() { "1.2.3" } else { "old" }
            );
            assert_eq!(
                fs::read_to_string(project.join(".env")).unwrap(),
                "original"
            );
        }

        // A dropped SSH session closes stdout/stderr before rollback runs.
        fs::write(project.join("VERSION"), "old").unwrap();
        fs::write(project.join(".env"), "original").unwrap();
        fs::write(project.join("scripts/easynet"), "exit 0").unwrap();
        let result = Command::new("sh")
            .arg("-c")
            .arg("exec 1>&- 2>&-; exec sh -c \"$1\"")
            .arg("_")
            .arg(&script)
            .env(
                "PATH",
                format!("{}:{}", root.display(), std::env::var("PATH").unwrap()),
            )
            .env("TARGET", &project)
            .env("FAULT", "changed")
            .output()
            .unwrap();
        assert!(!result.status.success());
        assert_eq!(
            fs::read_to_string(project.join("VERSION")).unwrap().trim(),
            "old"
        );
        assert_eq!(
            fs::read_to_string(project.join(".env")).unwrap(),
            "original"
        );
        assert!(root.join("backups").read_dir().unwrap().next().is_none());
    }

    #[test]
    fn log_snapshots_are_finite_and_validate_units() {
        let all = log_snapshot(None).unwrap();
        assert_eq!(all.matches(" -u ").count(), 6);
        assert!(all.ends_with("-n 40 --no-pager"));
        for (alias, unit) in [
            ("wg", "awg-quick@wg0.service"),
            ("hy2", "hysteria-server.service"),
            ("ss", "shadowsocks-rust-server.service"),
            ("custom@a.service", "custom@a.service"),
        ] {
            let cmd = log_snapshot(Some(alias)).unwrap();
            assert!(cmd.contains(unit));
            assert!(cmd.ends_with("-n 120 --no-pager"));
            assert!(!cmd.contains(" -f"));
        }
        for name in ["deploy", "deploy-log"] {
            assert_eq!(
                log_snapshot(Some(name)).unwrap(),
                "tail -n 120 /root/.easynet/logs/latest.log"
            );
        }
        for bad in ["", "--follow", "a;id", "a b", &"x".repeat(65)] {
            assert!(log_snapshot(Some(bad)).is_err());
        }
    }

    #[test]
    fn pinned_release_only() {
        let pin = "a".repeat(64);
        let command = upgrade_command("0.9.0", &pin).unwrap();
        assert!(command.contains("EASYNET_TARBALL_SHA256="));
        assert!(command.contains("cp -a"));
        assert!(command.contains("service_inactive"));
        assert!(command.contains("已回滚"));
        assert!(upgrade_command("0.9.0;exit", &pin).is_err());
        assert!(upgrade_command("0.9.0", "").is_err());
    }
    #[test]
    fn parses_server_traffic() {
        let parsed = parse_shell_traffic(
            "interface=eth0\nrx_bytes=12345\ntx_bytes=67890\nuptime_seconds=3600\n",
        )
        .unwrap();
        assert_eq!(parsed.interface, "eth0");
        assert_eq!(parsed.rx_bytes, 12345);
        assert_eq!(parsed.tx_bytes, 67890);
        assert_eq!(parsed.uptime_seconds, 3600);
        assert!(parse_shell_traffic("interface=eth0;rm -rf /\n").is_err());
        assert!(parse_shell_traffic("interface=eth0\nrx_bytes=x\n").is_err());
    }

    #[test]
    fn redacts_multiline() {
        assert_eq!(
            redact_logs("  前缀    : /hidden\n服务 active\n"),
            "[redacted]\n服务 active\n"
        );
        assert_eq!(
            redact_logs(
                "ok\nAuthorization: Bearer x\n-----BEGIN PRIVATE KEY-----\nabc\n-----END PRIVATE KEY-----\nhttps://example.com/path\nok"
            ),
            "ok\n[redacted]\n[redacted]\n[redacted]\n[redacted]\n[redacted]\nok"
        );
    }
}
