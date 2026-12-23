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
    Ok(format!(
        "cd {} && EASYNET_INSTALL_ONLY=true EASYNET_SKIP_SHA256=false EASYNET_TARBALL_SHA256={} bash scripts/easynet upgrade {} && test \"$(cat {}/VERSION)\" = {} && {}",
        deploy::INSTALL_DIR,
        sha.to_ascii_lowercase(),
        tag,
        deploy::INSTALL_DIR,
        tag,
        deploy::easynet_cmd(&["status"])
    ))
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
    #[test]
    fn pinned_release_only() {
        let pin = "a".repeat(64);
        assert!(
            upgrade_command("0.9.0", &pin)
                .unwrap()
                .contains("EASYNET_TARBALL_SHA256=")
        );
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
