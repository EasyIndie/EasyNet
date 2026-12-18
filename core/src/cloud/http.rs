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
            .timeout(Duration::from_secs(45));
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

    fn full_url(&self, url: &str) -> String {
        if url.starts_with("http://") || url.starts_with("https://") {
            url.to_string()
        } else if url.starts_with('/') {
            format!("{}{}", self.base.trim_end_matches('/'), url)
        } else {
            format!("{}/{}", self.base.trim_end_matches('/'), url)
        }
    }
}

impl Http for NativeHttp {
    fn request(&self, method: &str, url: &str, body: Option<&Value>) -> Result<Value, CloudError> {
        let full = self.full_url(url);
        if full.starts_with("https://") {
            if let Some(error) = &self.tls_error {
                return Err(message(format!("cannot initialize TLS: {error}")));
            }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn joins_relative_and_absolute_urls() {
        let http = NativeHttp::new("abc", "https://api.example.com/v2/");
        assert_eq!(http.full_url("/plans"), "https://api.example.com/v2/plans");
        assert_eq!(http.full_url("plans"), "https://api.example.com/v2/plans");
        assert_eq!(http.full_url("https://x.test/a"), "https://x.test/a");
    }
}
