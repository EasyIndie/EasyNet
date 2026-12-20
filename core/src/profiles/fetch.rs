//! Native HTTPS subscription fetching with strict limits.

use std::io::Read;
use std::sync::Arc;
use std::time::Duration;

use super::{ProfileError, redact_url};

pub const MAX_SUBSCRIPTION_BYTES: usize = 5 * 1024 * 1024;
pub const FETCH_TIMEOUT_SECS: u64 = 20;
pub const FETCH_REDIRECT_LIMIT: u32 = 5;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FetchedPayload {
    pub body: Vec<u8>,
    pub etag: String,
    pub last_modified: String,
}

pub fn validate_subscription_url(url: &str) -> Result<(), ProfileError> {
    let trimmed = url.trim();
    if trimmed.is_empty()
        || trimmed
            .chars()
            .any(|ch| ch.is_control() || ch.is_whitespace())
    {
        return Err(ProfileError::Fetch("订阅链接无效".into()));
    }
    let parsed =
        url::Url::parse(trimmed).map_err(|_| ProfileError::Fetch("订阅链接格式不正确".into()))?;
    if !matches!(parsed.scheme(), "http" | "https") {
        return Err(ProfileError::Fetch("订阅链接仅支持 http/https".into()));
    }
    if parsed.host_str().is_none() {
        return Err(ProfileError::Fetch("订阅链接缺少主机名".into()));
    }
    Ok(())
}

fn fetch_error(url: &str, message: &str) -> ProfileError {
    let _ = url;
    ProfileError::Fetch(message.to_string())
}

/// Fetches a subscription URL with native TLS, redirect/size/timeout bounds.
/// Error strings never include the URL path/query (which may contain tokens).
pub fn fetch_subscription(url: &str) -> Result<FetchedPayload, ProfileError> {
    validate_subscription_url(url)?;
    let trimmed = url.trim();
    let builder = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(10))
        .timeout(Duration::from_secs(FETCH_TIMEOUT_SECS))
        .redirects(FETCH_REDIRECT_LIMIT);
    let agent = if trimmed.starts_with("https://") {
        let connector = native_tls::TlsConnector::new()
            .map_err(|error| fetch_error(trimmed, &format!("无法初始化 TLS：{error}")))?;
        builder.tls_connector(Arc::new(connector)).build()
    } else {
        builder.build()
    };
    let response = agent
        .get(trimmed)
        .set("User-Agent", "EasyNet/0.9")
        .set("Accept", "*/*")
        .call()
        .map_err(|error| match error {
            ureq::Error::Status(status, _) => {
                fetch_error(trimmed, &format!("订阅请求失败（HTTP {status}）"))
            }
            ureq::Error::Transport(_) => fetch_error(trimmed, "订阅请求失败：网络或 TLS 异常"),
        })?;
    let status = response.status();
    if !(200..300).contains(&status) {
        return Err(fetch_error(
            trimmed,
            &format!("订阅请求失败（HTTP {status}）"),
        ));
    }
    let etag = response.header("etag").unwrap_or_default().to_string();
    let last_modified = response
        .header("last-modified")
        .unwrap_or_default()
        .to_string();
    let encoding = response
        .header("content-encoding")
        .unwrap_or_default()
        .to_ascii_lowercase();
    let reader: Box<dyn Read> = if encoding.contains("gzip") {
        Box::new(flate2::read::GzDecoder::new(response.into_reader()))
    } else {
        Box::new(response.into_reader())
    };
    let mut body = Vec::new();
    reader
        .take((MAX_SUBSCRIPTION_BYTES + 1) as u64)
        .read_to_end(&mut body)
        .map_err(|_| fetch_error(trimmed, "订阅响应读取失败"))?;
    if body.len() > MAX_SUBSCRIPTION_BYTES {
        return Err(fetch_error(trimmed, "订阅内容超过 5 MB 限制"));
    }
    if body.is_empty() {
        return Err(fetch_error(trimmed, "订阅内容为空"));
    }
    let _ = redact_url(trimmed);
    Ok(FetchedPayload {
        body,
        etag,
        last_modified,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use std::net::TcpListener;
    use std::thread;

    #[test]
    fn validates_only_http_urls() {
        assert!(validate_subscription_url("https://subscription.example.com/sub").is_ok());
        assert!(validate_subscription_url("http://127.0.0.1:8080/sub").is_ok());
        assert!(validate_subscription_url("file:///etc/passwd").is_err());
        assert!(validate_subscription_url("ftp://example.com/sub").is_err());
        assert!(validate_subscription_url("https://example.com/a b").is_err());
        assert!(validate_subscription_url("").is_err());
    }

    #[test]
    fn fetches_local_subscription_and_enforces_size() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let thread = thread::spawn(move || {
            for size in [12usize, MAX_SUBSCRIPTION_BYTES + 10] {
                let (mut stream, _) = listener.accept().unwrap();
                let mut request = [0u8; 1024];
                let _ = stream.read(&mut request);
                let body = vec![b'a'; size];
                let header = format!(
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nETag: \"abc\"\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                stream.write_all(header.as_bytes()).unwrap();
                stream.write_all(&body).unwrap();
            }
        });
        let url = format!("http://{addr}/secret?token=abc");
        let payload = fetch_subscription(&url).unwrap();
        assert_eq!(payload.body.len(), 12);
        assert_eq!(payload.etag, "\"abc\"");
        let error = fetch_subscription(&url).unwrap_err().to_string();
        assert!(error.contains("5 MB"));
        assert!(!error.contains("token=abc"));
        thread.join().unwrap();
    }
}
