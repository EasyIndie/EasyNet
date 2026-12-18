//! Minimal JSON HTTP transport for cloud providers.
//!
//! Uses the system `curl` binary with the authorization header passed via
//! stdin config so the provider API key never appears in process arguments or
//! logs. No third-party HTTP/TLS crate is added to the management core.

use std::io::Write;
use std::process::{Command, Stdio};

use serde_json::Value;

use super::{CloudError, message};

pub trait Http: Send + Sync {
    fn request(&self, method: &str, url: &str, body: Option<&Value>) -> Result<Value, CloudError>;
}

pub struct CurlHttp {
    api_key: String,
    base: String,
}

impl CurlHttp {
    pub fn new(api_key: impl Into<String>, base: impl Into<String>) -> Self {
        Self {
            api_key: api_key.into(),
            base: base.into(),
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

    fn config(&self, url: &str) -> String {
        format!(
            "url = \"{}\"\nheader = \"Authorization: Bearer {}\"\nheader = \"Accept: application/json\"\nheader = \"Content-Type: application/json\"\n",
            curl_quote(url),
            curl_quote(&self.api_key)
        )
    }
}

fn curl_quote(value: &str) -> String {
    value.replace('\\', "\\\\").replace('"', "\\\"")
}

impl Http for CurlHttp {
    fn request(&self, method: &str, url: &str, body: Option<&Value>) -> Result<Value, CloudError> {
        let full = self.full_url(url);
        let mut command = Command::new("curl");
        command
            .arg("-sS")
            .arg("--max-time")
            .arg("45")
            .arg("--connect-timeout")
            .arg("10")
            .arg("-X")
            .arg(method)
            .arg("-K")
            .arg("-")
            .arg("-w")
            .arg("\n%{http_code}")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        if let Some(body) = body {
            let text = serde_json::to_string(body).map_err(|e| message(e.to_string()))?;
            command.arg("--data-binary").arg(text);
        }
        let mut child = command
            .spawn()
            .map_err(|e| message(format!("cannot run curl: {e}")))?;
        if let Some(mut stdin) = child.stdin.take() {
            let config = self.config(&full);
            stdin
                .write_all(config.as_bytes())
                .map_err(|e| message(format!("cannot write curl config: {e}")))?;
        }
        let output = child
            .wait_with_output()
            .map_err(|e| message(format!("curl failed: {e}")))?;
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        if !output.status.success() {
            return Err(message(if stderr.is_empty() {
                "curl failed".into()
            } else {
                stderr
            }));
        }
        let stdout = String::from_utf8_lossy(&output.stdout);
        let (json_text, status_text) = stdout
            .rsplit_once('\n')
            .ok_or_else(|| message("invalid curl response"))?;
        let status: u16 = status_text
            .trim()
            .parse()
            .map_err(|_| message(format!("invalid HTTP status {status_text:?}")))?;
        if !(200..300).contains(&status) {
            return Err(CloudError::Http {
                status,
                message: json_text.trim().to_string(),
            });
        }
        if json_text.trim().is_empty() {
            return Ok(Value::Null);
        }
        serde_json::from_str(json_text)
            .map_err(|e| message(format!("invalid provider JSON response: {e}")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn curl_config_escapes_quotes_and_backslashes() {
        let http = CurlHttp::new("abc", "https://api.example.com/v2");
        let config = http.config("https://api.example.com/v2/instances");
        assert!(config.contains("url = \"https://api.example.com/v2/instances\""));
        assert!(config.contains("Authorization: Bearer abc"));
        assert_eq!(curl_quote("a\"b\\c"), "a\\\"b\\\\c");
    }

    #[test]
    fn joins_relative_and_absolute_urls() {
        let http = CurlHttp::new("abc", "https://api.example.com/v2/");
        assert_eq!(http.full_url("/plans"), "https://api.example.com/v2/plans");
        assert_eq!(http.full_url("plans"), "https://api.example.com/v2/plans");
        assert_eq!(http.full_url("https://x.test/a"), "https://x.test/a");
    }
}
