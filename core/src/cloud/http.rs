//! Minimal JSON HTTP transport for cloud providers and DNS APIs.
//!
//! Uses a native Rust HTTP client (ureq + native-tls) so it works on mobile
//! apps without an external `curl` binary. On Apple platforms native-tls uses
//! the system Security framework; on Android/Linux it uses vendored OpenSSL.
//! The provider API key only lives in request headers in memory.

use std::sync::Arc;
use std::time::Duration;

use serde_json::Value;
use ureq::Agent;
use url::Url;

use super::{CloudError, message};

pub trait Http: Send + Sync {
    fn request(&self, method: &str, url: &str, body: Option<&Value>) -> Result<Value, CloudError>;
}

pub struct NativeHttp {
    api_key: String,
    base: String,
    agent: Agent,
    tls_error: Option<String>,
}

impl NativeHttp {
    pub fn new(api_key: impl Into<String>, base: impl Into<String>) -> Self {
        let builder = ureq::AgentBuilder::new()
            .timeout_connect(Duration::from_secs(10))
            .timeout(Duration::from_secs(45))
            // Never let ureq follow redirects automatically: Authorization must
            // not be forwarded to another origin.
            .redirects(0);
        let (agent, tls_error) = match native_tls::TlsConnector::new() {
            Ok(connector) => (builder.tls_connector(Arc::new(connector)).build(), None),
            Err(error) => (builder.build(), Some(error.to_string())),
        };
        Self {
            api_key: api_key.into(),
            base: base.into(),
            agent,
            tls_error,
        }
    }

    fn full_url(&self, url: &str) -> Result<String, CloudError> {
        let base = Url::parse(&self.base).map_err(|_| message("invalid provider base URL"))?;
        if base.scheme() != "https" {
            return Err(message("provider base URL must use HTTPS"));
        }
        let absolute = url.starts_with("http://") || url.starts_with("https://");
        let raw = if absolute {
            url.to_string()
        } else if url.starts_with('/') {
            format!("{}{}", self.base.trim_end_matches('/'), url)
        } else {
            format!("{}/{}", self.base.trim_end_matches('/'), url)
        };
        let target = Url::parse(&raw).map_err(|_| message("invalid provider request URL"))?;
        if target.scheme() != "https"
            || target.scheme() != base.scheme()
            || target.host_str() != base.host_str()
            || target.port_or_known_default() != base.port_or_known_default()
        {
            return Err(message(
                "refusing to send provider credentials to a different origin",
            ));
        }
        Ok(target.to_string())
    }
}

impl Http for NativeHttp {
    fn request(&self, method: &str, url: &str, body: Option<&Value>) -> Result<Value, CloudError> {
        let full = self.full_url(url)?;
        if full.starts_with("https://")
            && let Some(error) = &self.tls_error
        {
            return Err(message(format!("cannot initialize TLS: {error}")));
        }
        let request = self
            .agent
            .request(method, &full)
            .set("Authorization", &format!("Bearer {}", self.api_key))
            .set("Accept", "application/json")
            .set("Content-Type", "application/json");
        let response = match body {
            Some(body) => {
                let text = serde_json::to_string(body).map_err(|e| message(e.to_string()))?;
                request.send_string(&text)
            }
            None => request.call(),
        };
        let (status, text) = match response {
            Ok(response) => {
                let status = response.status();
                let text = response
                    .into_string()
                    .map_err(|e| message(format!("invalid provider response: {e}")))?;
                (status, text)
            }
            Err(ureq::Error::Status(status, response)) => {
                let text = response.into_string().unwrap_or_default();
                (status, text)
            }
            Err(ureq::Error::Transport(error)) => {
                return Err(message(format!("HTTP transport error: {error}")));
            }
        };
        if !(200..300).contains(&status) {
            return Err(CloudError::Http {
                status,
                message: text.trim().to_string(),
            });
        }
        if text.trim().is_empty() {
            return Ok(Value::Null);
        }
        serde_json::from_str(&text)
            .map_err(|e| message(format!("invalid provider JSON response: {e}")))
    }
}

/// Posts application/x-www-form-urlencoded data to an absolute URL (OAuth token endpoint).
pub fn post_form(url: &str, fields: &[(&str, &str)]) -> Result<Value, CloudError> {
    fn encode(value: &str) -> String {
        let mut out = String::new();
        for byte in value.bytes() {
            match byte {
                b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                    out.push(byte as char);
                }
                _ => out.push_str(&format!("%{byte:02X}")),
            }
        }
        out
    }
    let mut body = String::new();
    for (index, (key, value)) in fields.iter().enumerate() {
        if index > 0 {
            body.push('&');
        }
        body.push_str(&encode(key));
        body.push('=');
        body.push_str(&encode(value));
    }
    let parsed = Url::parse(url).map_err(|_| message("invalid OAuth token endpoint URL"))?;
    if parsed.scheme() != "https" {
        return Err(message("OAuth token endpoint must use HTTPS"));
    }
    let builder = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(10))
        .timeout(Duration::from_secs(45))
        .redirects(0);
    let connector = native_tls::TlsConnector::new()
        .map_err(|error| message(format!("cannot initialize TLS: {error}")))?;
    let agent = builder.tls_connector(Arc::new(connector)).build();
    let response = agent
        .post(url)
        .set("Accept", "application/json")
        .set("Content-Type", "application/x-www-form-urlencoded")
        .send_string(&body);
    let (status, text) = match response {
        Ok(response) => {
            let status = response.status();
            let text = response
                .into_string()
                .map_err(|error| message(format!("invalid OAuth response: {error}")))?;
            (status, text)
        }
        Err(ureq::Error::Status(status, response)) => {
            let text = response.into_string().unwrap_or_default();
            (status, text)
        }
        Err(ureq::Error::Transport(error)) => {
            return Err(message(format!("OAuth transport error: {error}")));
        }
    };
    if !(200..300).contains(&status) {
        return Err(message(format!(
            "OAuth token endpoint returned HTTP {status}: {}",
            text.trim()
        )));
    }
    serde_json::from_str(&text)
        .map_err(|error| message(format!("invalid OAuth JSON response: {error}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn joins_relative_urls_and_rejects_cross_origin_absolute_urls() {
        let http = NativeHttp::new("abc", "https://api.example.com/v2");
        assert_eq!(
            http.full_url("/plans").unwrap(),
            "https://api.example.com/v2/plans"
        );
        assert_eq!(
            http.full_url("plans").unwrap(),
            "https://api.example.com/v2/plans"
        );
        assert_eq!(
            http.full_url("https://api.example.com/v2/instances")
                .unwrap(),
            "https://api.example.com/v2/instances"
        );
        assert!(http.full_url("https://x.test/a").is_err());
        assert!(http.full_url("http://api.example.com/v2/plans").is_err());
        assert!(
            http.full_url("https://api.example.com.evil.test/v2")
                .is_err()
        );
    }
}
