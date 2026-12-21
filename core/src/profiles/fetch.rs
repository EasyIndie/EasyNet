//! Native HTTPS subscription fetching with strict limits, SSRF protection and
//! manual redirect validation.

use std::io::{self, Read};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, ToSocketAddrs};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use base64::Engine as _;
use base64::engine::general_purpose::{STANDARD, STANDARD_NO_PAD, URL_SAFE, URL_SAFE_NO_PAD};
use url::Url;

use super::{ProfileError, redact_url};

pub const MAX_SUBSCRIPTION_BYTES: usize = 5 * 1024 * 1024;
pub const FETCH_TIMEOUT_SECS: u64 = 20;
pub const FETCH_REDIRECT_LIMIT: u32 = 5;
const MAX_URL_LEN: usize = 4096;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FetchedPayload {
    pub body: Vec<u8>,
    pub etag: String,
    pub last_modified: String,
}

#[derive(Debug, Clone)]
pub enum FetchOutcome {
    Fetched(FetchedPayload),
    NotModified { etag: String, last_modified: String },
}

#[derive(Debug, Clone, Copy)]
struct FetchPolicy {
    /// Test-only escape hatch for local HTTP fixtures. Never enabled in production.
    allow_insecure_local: bool,
}

const STRICT: FetchPolicy = FetchPolicy {
    allow_insecure_local: false,
};

fn is_local_host(host: &str) -> bool {
    let host = host.trim_matches(['[', ']']);
    matches!(host, "localhost" | "127.0.0.1" | "::1")
}

pub(crate) fn is_public_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(ip) => is_public_v4(ip),
        IpAddr::V6(ip) => is_public_v6(ip),
    }
}

fn is_public_v4(ip: Ipv4Addr) -> bool {
    let o = ip.octets();
    !(o[0] == 0
        || o[0] == 10
        || o[0] == 127
        || (o[0] == 100 && (64..=127).contains(&o[1]))
        || (o[0] == 169 && o[1] == 254)
        || (o[0] == 172 && (16..=31).contains(&o[1]))
        || (o[0] == 192 && o[1] == 168)
        || (o[0] == 198 && (o[1] == 18 || o[1] == 19))
        || (o[0] == 192 && o[1] == 0 && o[2] == 2)
        || (o[0] == 198 && o[1] == 51 && o[2] == 100)
        || (o[0] == 203 && o[1] == 0 && o[2] == 113)
        || o[0] >= 224)
}

/// Local TUN proxies (for example Shadowrocket / Clash fake-IP mode) answer
/// system DNS queries with addresses from 198.18.0.0/15 and route them locally
/// to the proxy. Hostnames resolving into this range must stay fetchable when
/// another local tunnel owns system DNS; literal URLs in this range remain
/// rejected by `validate_url_with_policy`.
fn is_tun_fake_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(ip) => {
            let octets = ip.octets();
            octets[0] == 198 && matches!(octets[1], 18 | 19)
        }
        IpAddr::V6(_) => false,
    }
}

fn resolved_ip_allowed(ip: IpAddr, policy: FetchPolicy) -> bool {
    is_public_ip(ip) || is_tun_fake_ip(ip) || (policy.allow_insecure_local && ip.is_loopback())
}

fn is_public_v6(ip: Ipv6Addr) -> bool {
    if let Some(mapped) = ip.to_ipv4_mapped() {
        return is_public_v4(mapped);
    }
    let segments = ip.segments();
    !(ip.is_loopback()
        || ip.is_unspecified()
        || ip.is_multicast()
        || (segments[0] & 0xfe00) == 0xfc00
        || (segments[0] & 0xffc0) == 0xfe80)
}

fn resolve_subscription_url_with_policy(
    input: &str,
    policy: FetchPolicy,
) -> Result<String, ProfileError> {
    let trimmed = input.trim();
    let Some(rest) = trimmed
        .strip_prefix("sub://")
        .or_else(|| trimmed.strip_prefix("SUB://"))
    else {
        validate_url_with_policy(trimmed, policy)?;
        return Ok(trimmed.to_string());
    };
    let rest = rest.trim();
    if rest.is_empty() {
        return Err(ProfileError::Fetch("sub:// 链接缺少订阅内容".into()));
    }
    if rest.starts_with("http://") || rest.starts_with("https://") {
        validate_url_with_policy(rest, policy)?;
        return Ok(rest.to_string());
    }
    let compact: String = rest.chars().filter(|ch| !ch.is_whitespace()).collect();
    for engine in [&STANDARD, &STANDARD_NO_PAD, &URL_SAFE, &URL_SAFE_NO_PAD] {
        if let Ok(bytes) = engine.decode(compact.as_bytes())
            && let Ok(decoded) = String::from_utf8(bytes)
        {
            let decoded = decoded.trim();
            if (decoded.starts_with("http://") || decoded.starts_with("https://"))
                && validate_url_with_policy(decoded, policy).is_ok()
            {
                return Ok(decoded.to_string());
            }
        }
    }
    let percent_decoded = percent_encoding::percent_decode_str(rest)
        .decode_utf8_lossy()
        .trim()
        .to_string();
    if (percent_decoded.starts_with("http://") || percent_decoded.starts_with("https://"))
        && validate_url_with_policy(&percent_decoded, policy).is_ok()
    {
        return Ok(percent_decoded);
    }
    Err(ProfileError::Fetch(
        "sub:// 链接解析失败：内容不是有效的 HTTPS 订阅链接".into(),
    ))
}

/// Resolves Shadowrocket-style `sub://<base64(url)>` wrappers to the real
/// HTTPS subscription URL. Only HTTPS URLs are accepted.
pub fn resolve_subscription_url(input: &str) -> Result<String, ProfileError> {
    resolve_subscription_url_with_policy(input, STRICT)
}

fn validate_url_with_policy(input: &str, policy: FetchPolicy) -> Result<Url, ProfileError> {
    let trimmed = input.trim();
    if trimmed.is_empty()
        || trimmed.len() > MAX_URL_LEN
        || trimmed
            .chars()
            .any(|ch| ch.is_control() || ch.is_whitespace())
    {
        return Err(ProfileError::Fetch("订阅链接无效".into()));
    }
    let parsed =
        Url::parse(trimmed).map_err(|_| ProfileError::Fetch("订阅链接格式不正确".into()))?;
    if !parsed.username().is_empty() || parsed.password().is_some() {
        return Err(ProfileError::Fetch("订阅链接不能包含用户名或密码".into()));
    }
    let host = parsed
        .host_str()
        .ok_or_else(|| ProfileError::Fetch("订阅链接缺少主机名".into()))?;
    let host = host.trim_matches(['[', ']']);
    match parsed.scheme() {
        "https" => {}
        "http" if policy.allow_insecure_local && is_local_host(host) => {}
        "http" => {
            return Err(ProfileError::Fetch(
                "订阅链接必须使用 HTTPS（拒绝明文 HTTP）".into(),
            ));
        }
        _ => return Err(ProfileError::Fetch("订阅链接仅支持 HTTPS".into())),
    }
    if let Ok(ip) = host.parse::<IpAddr>()
        && !is_public_ip(ip)
        && !(policy.allow_insecure_local && is_local_host(host))
    {
        return Err(ProfileError::Fetch(
            "订阅主机指向私有或本地网络，拒绝访问".into(),
        ));
    }
    Ok(parsed)
}

pub fn validate_subscription_url(url: &str) -> Result<(), ProfileError> {
    validate_url_with_policy(url, STRICT).map(|_| ())
}

fn validate_public_host(url: &Url, policy: FetchPolicy) -> Result<(), ProfileError> {
    let host = url
        .host_str()
        .ok_or_else(|| ProfileError::Fetch("订阅链接缺少主机名".into()))?;
    let host_trimmed = host.trim_matches(['[', ']']);
    if policy.allow_insecure_local && is_local_host(host_trimmed) {
        return Ok(());
    }
    if let Ok(ip) = host_trimmed.parse::<IpAddr>()
        && !is_public_ip(ip)
    {
        return Err(ProfileError::Fetch(
            "订阅主机指向私有或本地网络，拒绝访问".into(),
        ));
    }
    // Hostnames are validated again by the custom resolver at connection time,
    // so the check and the actual socket connection use the same DNS answer.
    Ok(())
}

fn safe_resolver(
    policy: FetchPolicy,
    error_slot: Arc<Mutex<Option<String>>>,
) -> impl Fn(&str) -> io::Result<Vec<SocketAddr>> + Send + Sync + 'static {
    move |netloc| {
        let record_error = |message: &str| {
            if let Ok(mut guard) = error_slot.lock() {
                *guard = Some(message.to_string());
            }
        };
        let addresses: Vec<SocketAddr> = match netloc.to_socket_addrs() {
            Ok(iter) => iter.collect(),
            Err(_) => {
                record_error("无法解析订阅主机");
                return Err(io::Error::new(
                    io::ErrorKind::NotFound,
                    "cannot resolve subscription host",
                ));
            }
        };
        if addresses.is_empty() {
            record_error("无法解析订阅主机");
            return Err(io::Error::new(
                io::ErrorKind::NotFound,
                "subscription host resolved to no addresses",
            ));
        }
        for address in &addresses {
            let ip = address.ip();
            if !resolved_ip_allowed(ip, policy) {
                record_error("订阅主机解析到私有或本地网络，拒绝访问");
                return Err(io::Error::new(
                    io::ErrorKind::PermissionDenied,
                    "subscription host resolved to a private or local address",
                ));
            }
        }
        Ok(addresses)
    }
}

fn fetch_error(message: &str) -> ProfileError {
    ProfileError::Fetch(message.to_string())
}

fn fetch_with_policy(
    url: &str,
    etag: &str,
    last_modified: &str,
    policy: FetchPolicy,
) -> Result<FetchOutcome, ProfileError> {
    let resolved = resolve_subscription_url_with_policy(url, policy)?;
    let mut current = Url::parse(&resolved).map_err(|_| fetch_error("订阅链接格式不正确"))?;
    validate_public_host(&current, policy)?;

    let resolver_error: Arc<Mutex<Option<String>>> = Arc::new(Mutex::new(None));
    let builder = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(10))
        .timeout(Duration::from_secs(FETCH_TIMEOUT_SECS))
        .redirects(0)
        .resolver(safe_resolver(policy, resolver_error.clone()));
    let agent = if current.scheme() == "https" {
        let connector =
            native_tls::TlsConnector::new().map_err(|_| fetch_error("无法初始化 TLS"))?;
        builder.tls_connector(Arc::new(connector)).build()
    } else {
        builder.build()
    };

    let started = Instant::now();
    let mut redirects = 0u32;
    loop {
        if started.elapsed() > Duration::from_secs(FETCH_TIMEOUT_SECS) {
            return Err(fetch_error("订阅请求超时"));
        }
        validate_url_with_policy(current.as_str(), policy)?;
        validate_public_host(&current, policy)?;
        let mut request = agent
            .get(current.as_str())
            .set("User-Agent", "EasyNet/0.9")
            .set("Accept", "*/*");
        if !etag.trim().is_empty() {
            request = request.set("If-None-Match", etag.trim());
        }
        if !last_modified.trim().is_empty() {
            request = request.set("If-Modified-Since", last_modified.trim());
        }
        if let Ok(mut guard) = resolver_error.lock() {
            *guard = None;
        }
        let response = match request.call() {
            Ok(response) => response,
            Err(ureq::Error::Status(status, response)) => {
                let is_redirect = matches!(status, 301 | 302 | 303 | 307 | 308);
                let is_not_modified = status == 304;
                if !is_redirect && !is_not_modified {
                    return Err(fetch_error(&format!("订阅请求失败（HTTP {status}）")));
                }
                // Handled below with the normal response path.
                if is_redirect {
                    if redirects >= FETCH_REDIRECT_LIMIT {
                        return Err(fetch_error("订阅重定向次数过多"));
                    }
                    let location = response
                        .header("location")
                        .ok_or_else(|| fetch_error("订阅重定向缺少目标地址"))?;
                    let next = current
                        .join(location)
                        .map_err(|_| fetch_error("订阅重定向地址无效"))?;
                    validate_url_with_policy(next.as_str(), policy)?;
                    validate_public_host(&next, policy)?;
                    current = next;
                    redirects += 1;
                    continue;
                }
                if is_not_modified && (!etag.trim().is_empty() || !last_modified.trim().is_empty())
                {
                    let next_etag = response
                        .header("etag")
                        .filter(|value| !value.trim().is_empty())
                        .unwrap_or(etag)
                        .to_string();
                    let next_lm = response
                        .header("last-modified")
                        .filter(|value| !value.trim().is_empty())
                        .unwrap_or(last_modified)
                        .to_string();
                    return Ok(FetchOutcome::NotModified {
                        etag: next_etag,
                        last_modified: next_lm,
                    });
                }
                return Err(fetch_error(&format!("订阅请求失败（HTTP {status}）")));
            }
            Err(ureq::Error::Transport(_)) => {
                if let Some(message) = resolver_error.lock().ok().and_then(|guard| guard.clone()) {
                    return Err(fetch_error(&message));
                }
                return Err(fetch_error("订阅请求失败：网络或 TLS 异常"));
            }
        };
        let status = response.status();
        if matches!(status, 301 | 302 | 303 | 307 | 308) {
            if redirects >= FETCH_REDIRECT_LIMIT {
                return Err(fetch_error("订阅重定向次数过多"));
            }
            let location = response
                .header("location")
                .ok_or_else(|| fetch_error("订阅重定向缺少目标地址"))?;
            let next = current
                .join(location)
                .map_err(|_| fetch_error("订阅重定向地址无效"))?;
            validate_url_with_policy(next.as_str(), policy)?;
            validate_public_host(&next, policy)?;
            current = next;
            redirects += 1;
            continue;
        }
        let response_etag = response.header("etag").unwrap_or_default().to_string();
        let response_last_modified = response
            .header("last-modified")
            .unwrap_or_default()
            .to_string();
        if status == 304 {
            if etag.trim().is_empty() && last_modified.trim().is_empty() {
                return Err(fetch_error("订阅请求失败（HTTP 304）"));
            }
            return Ok(FetchOutcome::NotModified {
                etag: if response_etag.trim().is_empty() {
                    etag.to_string()
                } else {
                    response_etag
                },
                last_modified: if response_last_modified.trim().is_empty() {
                    last_modified.to_string()
                } else {
                    response_last_modified
                },
            });
        }
        if !(200..300).contains(&status) {
            return Err(fetch_error(&format!("订阅请求失败（HTTP {status}）")));
        }
        let encoding = response
            .header("content-encoding")
            .unwrap_or_default()
            .to_ascii_lowercase();
        let body = {
            let reader: Box<dyn Read> = if encoding.contains("gzip") {
                Box::new(flate2::read::GzDecoder::new(response.into_reader()))
            } else {
                Box::new(response.into_reader())
            };
            let mut body = Vec::new();
            reader
                .take((MAX_SUBSCRIPTION_BYTES + 1) as u64)
                .read_to_end(&mut body)
                .map_err(|_| fetch_error("订阅响应读取失败"))?;
            body
        };
        if body.len() > MAX_SUBSCRIPTION_BYTES {
            return Err(fetch_error("订阅内容超过 5 MB 限制"));
        }
        if body.is_empty() {
            return Err(fetch_error("订阅内容为空"));
        }
        let _ = redact_url(current.as_str());
        return Ok(FetchOutcome::Fetched(FetchedPayload {
            body,
            etag: response_etag,
            last_modified: response_last_modified,
        }));
    }
}

/// Fetches a subscription URL with native TLS, strict HTTPS, public-host
/// validation, manual redirect validation and size/timeout bounds. Error
/// strings never include URL paths or query strings.
pub fn fetch_subscription(url: &str) -> Result<FetchedPayload, ProfileError> {
    match fetch_with_policy(url, "", "", STRICT)? {
        FetchOutcome::Fetched(payload) => Ok(payload),
        FetchOutcome::NotModified { .. } => Err(fetch_error("订阅请求失败（HTTP 304）")),
    }
}

/// Conditional fetch used by profile refresh. Returns `NotModified` on HTTP 304
/// so callers can keep the existing parsed/rendered config.
pub fn fetch_subscription_conditional(
    url: &str,
    etag: &str,
    last_modified: &str,
) -> Result<FetchOutcome, ProfileError> {
    fetch_with_policy(url, etag, last_modified, STRICT)
}

#[cfg(test)]
pub(crate) fn resolve_subscription_url_test(input: &str) -> Result<String, ProfileError> {
    resolve_subscription_url_with_policy(
        input,
        FetchPolicy {
            allow_insecure_local: true,
        },
    )
}

#[cfg(test)]
pub(crate) fn fetch_subscription_test(url: &str) -> Result<FetchedPayload, ProfileError> {
    let policy = FetchPolicy {
        allow_insecure_local: true,
    };
    match fetch_with_policy(url, "", "", policy)? {
        FetchOutcome::Fetched(payload) => Ok(payload),
        FetchOutcome::NotModified { .. } => Err(fetch_error("订阅请求失败（HTTP 304）")),
    }
}

#[cfg(test)]
pub(crate) fn fetch_subscription_conditional_test(
    url: &str,
    etag: &str,
    last_modified: &str,
) -> Result<FetchOutcome, ProfileError> {
    fetch_with_policy(
        url,
        etag,
        last_modified,
        FetchPolicy {
            allow_insecure_local: true,
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use std::net::TcpListener;
    use std::thread;

    #[test]
    fn validates_https_and_rejects_http_and_private_hosts() {
        assert!(validate_subscription_url("https://subscription.example.com/sub").is_ok());
        assert!(validate_subscription_url("http://127.0.0.1:8080/sub").is_err());
        assert!(validate_subscription_url("https://127.0.0.1/sub").is_err());
        assert!(validate_subscription_url("https://10.0.0.1/sub").is_err());
        assert!(validate_subscription_url("https://[::1]/sub").is_err());
        assert!(validate_subscription_url("file:///etc/passwd").is_err());
        assert!(validate_subscription_url("ftp://example.com/sub").is_err());
        assert!(validate_subscription_url("https://example.com/a b").is_err());
        assert!(validate_subscription_url("https://user:pass@example.com/sub").is_err());
        assert!(validate_subscription_url("").is_err());
    }

    #[test]
    fn allows_tun_fake_ip_dns_answers_but_not_literal_urls() {
        assert!(is_tun_fake_ip("198.18.0.28".parse().unwrap()));
        assert!(is_tun_fake_ip("198.19.255.1".parse().unwrap()));
        assert!(!is_tun_fake_ip("198.20.0.1".parse().unwrap()));
        assert!(resolved_ip_allowed("198.18.0.28".parse().unwrap(), STRICT));
        assert!(!resolved_ip_allowed("10.0.0.1".parse().unwrap(), STRICT));
        assert!(!resolved_ip_allowed("127.0.0.1".parse().unwrap(), STRICT));
        assert!(validate_subscription_url("https://198.18.0.28/sub").is_err());
    }

    #[test]
    fn resolves_shadowrocket_sub_wrapper() {
        let target = "https://subscription.example.com/sub?token=test";
        let wrapped = format!("sub://{}", STANDARD.encode(target));
        assert_eq!(resolve_subscription_url(&wrapped).unwrap(), target);
        let no_pad = format!("sub://{}", STANDARD_NO_PAD.encode(target));
        assert_eq!(resolve_subscription_url(&no_pad).unwrap(), target);
        assert_eq!(
            resolve_subscription_url("https://subscription.example.com/sub").unwrap(),
            "https://subscription.example.com/sub"
        );
        assert!(resolve_subscription_url("sub://not-valid-base64").is_err());
        let bad = format!("sub://{}", STANDARD.encode("file:///etc/passwd"));
        assert!(resolve_subscription_url(&bad).is_err());
        let http = format!("sub://{}", STANDARD.encode("http://example.com/sub"));
        assert!(resolve_subscription_url(&http).is_err());
    }

    #[test]
    fn fetches_local_subscription_and_enforces_size_and_conditional_get() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let thread = thread::spawn(move || {
            // 1) normal body
            // 2) oversized body
            // 3) conditional GET -> 304
            for index in 0..3usize {
                let (mut stream, _) = listener.accept().unwrap();
                let mut request = [0u8; 4096];
                let _ = stream.read(&mut request);
                if index == 2 {
                    let request_text = String::from_utf8_lossy(&request);
                    assert!(
                        request_text.contains("If-None-Match: \"abc\""),
                        "{request_text}"
                    );
                    stream
                        .write_all(
                            b"HTTP/1.1 304 Not Modified\r\nETag: \"abc2\"\r\nConnection: close\r\n\r\n",
                        )
                        .unwrap();
                    continue;
                }
                let size = if index == 0 {
                    12usize
                } else {
                    MAX_SUBSCRIPTION_BYTES + 10
                };
                let body = vec![b'a'; size];
                let header = format!(
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nETag: \"abc\"\r\nLast-Modified: Wed, 01 Jan 2025 00:00:00 GMT\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                stream.write_all(header.as_bytes()).unwrap();
                stream.write_all(&body).unwrap();
            }
        });
        let url = format!("http://{addr}/secret?token=abc");
        let payload = fetch_subscription_test(&url).unwrap();
        assert_eq!(payload.body.len(), 12);
        assert_eq!(payload.etag, "\"abc\"");
        let error = fetch_subscription_test(&url).unwrap_err().to_string();
        assert!(error.contains("5 MB"), "{error}");
        assert!(!error.contains("token=abc"));
        let outcome =
            fetch_subscription_conditional_test(&url, &payload.etag, &payload.last_modified)
                .unwrap();
        match outcome {
            FetchOutcome::NotModified { etag, .. } => assert_eq!(etag, "\"abc2\""),
            other => panic!("expected not modified, got {other:?}"),
        }
        thread.join().unwrap();
    }

    #[test]
    fn resolver_rejects_private_addresses_and_allows_public_only() {
        let slot = Arc::new(Mutex::new(None));
        let strict = safe_resolver(STRICT, slot.clone());
        assert!(strict("127.0.0.1:443").is_err());
        assert!(strict("10.0.0.1:443").is_err());
        assert!(slot.lock().unwrap().as_deref().is_some());
        let local = FetchPolicy {
            allow_insecure_local: true,
        };
        let test_slot = Arc::new(Mutex::new(None));
        let test = safe_resolver(local, test_slot);
        assert!(test("127.0.0.1:8080").is_ok());
        assert!(test("10.0.0.1:443").is_err());
    }

    #[test]
    fn redirects_are_manual_and_private_targets_are_rejected() {
        // Use the test policy so the initial local HTTP hop is allowed; the
        // redirect to a non-loopback private host must still be rejected.
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let thread = thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut request = [0u8; 2048];
            let _ = stream.read(&mut request);
            let _ = stream.write_all(
                b"HTTP/1.1 302 Found\r\nLocation: https://10.0.0.1/secret\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
            );
        });
        let url = format!("http://{addr}/start");
        let error = fetch_subscription_test(&url).unwrap_err().to_string();
        assert!(error.contains("私有"), "{error}");
        thread.join().unwrap();
    }
}
