//! Runs commands on a user's server over SSH.
//!
//! Host keys are trusted only through the app's own known_hosts file, which the
//! user fills by explicitly confirming a fingerprint (see Trust). Authentication
//! uses the user's SSH agent, falling back to unencrypted default key files.

use std::fmt;
use std::fs::{self, DirBuilder, OpenOptions};
use std::io::{self, Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::time::Duration;

use base64::Engine as _;
use base64::engine::general_purpose::{STANDARD, STANDARD_NO_PAD};
use sha2::{Digest, Sha256};
use ssh2::{CheckResult, ExtendedData, KnownHostFileKind, Session};

const DIAL_TIMEOUT: Duration = Duration::from_secs(15);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Endpoint {
    pub host: String,
    pub port: u16,
    pub user: String,
}

impl Endpoint {
    pub fn new(host: impl Into<String>, port: u16, user: impl Into<String>) -> Self {
        Self {
            host: host.into(),
            port,
            user: user.into(),
        }
    }

    pub fn addr(&self) -> String {
        if self.host.contains(':') && !self.host.starts_with('[') {
            format!("[{}]:{}", self.host, self.port)
        } else {
            format!("{}:{}", self.host, self.port)
        }
    }
}

/// Normalizes an endpoint address to the known_hosts host field.
pub fn normalize_host(ep: &Endpoint) -> String {
    let host = ep.host.trim_start_matches('[').trim_end_matches(']');
    if ep.port == 22 {
        host.to_string()
    } else {
        format!("[{host}]:{}", ep.port)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RemoteError {
    /// The server's host key is not in the app's known_hosts.
    Untrusted,
    /// The server presented a different key than the trusted one.
    HostKeyChanged,
    Message(String),
}

impl RemoteError {
    pub fn message(message: impl Into<String>) -> Self {
        Self::Message(message.into())
    }
}

impl fmt::Display for RemoteError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Untrusted => {
                f.write_str("host key not trusted yet; run `server trust` first")
            }
            Self::HostKeyChanged => f.write_str(
                "HOST KEY CHANGED: the server key differs from the trusted one; refusing to connect",
            ),
            Self::Message(message) => f.write_str(message),
        }
    }
}

impl std::error::Error for RemoteError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HostKey {
    pub blob: Vec<u8>,
    pub algorithm: String,
    pub fingerprint: String,
}

fn read_ssh_string<'a>(data: &'a [u8], offset: &mut usize) -> Option<&'a [u8]> {
    if *offset + 4 > data.len() {
        return None;
    }
    let len = u32::from_be_bytes(data[*offset..*offset + 4].try_into().ok()?) as usize;
    *offset += 4;
    if *offset + len > data.len() {
        return None;
    }
    let value = &data[*offset..*offset + len];
    *offset += len;
    Some(value)
}

impl HostKey {
    pub fn from_blob(blob: Vec<u8>) -> Result<Self, RemoteError> {
        let mut offset = 0;
        let algorithm = read_ssh_string(&blob, &mut offset)
            .and_then(|bytes| std::str::from_utf8(bytes).ok())
            .ok_or_else(|| RemoteError::message("invalid SSH host key"))?
            .to_string();
        let digest = Sha256::digest(&blob);
        let fingerprint = format!("SHA256:{}", STANDARD_NO_PAD.encode(digest));
        Ok(Self {
            blob,
            algorithm,
            fingerprint,
        })
    }

    pub fn known_hosts_line(&self, ep: &Endpoint) -> String {
        format!(
            "{} {} {}\n",
            normalize_host(ep),
            self.algorithm,
            STANDARD.encode(&self.blob)
        )
    }
}

/// Fetches the server's host key; no authentication happens.
pub fn fetch_host_key(ep: &Endpoint) -> Result<HostKey, RemoteError> {
    fetch_host_key_timeout(ep, DIAL_TIMEOUT)
}

/// Fetches the server's host key with a caller-provided connect/handshake
/// timeout. Used by quick liveness checks before starting a VPN tunnel.
pub fn fetch_host_key_timeout(ep: &Endpoint, timeout: Duration) -> Result<HostKey, RemoteError> {
    let mut session = connect_session(ep, timeout)?;
    session.set_timeout(timeout.as_millis() as u32);
    session.handshake().map_err(ssh_error)?;
    let (blob, _kind) = session
        .host_key()
        .ok_or_else(|| RemoteError::message("server did not present a host key"))?;
    let key = HostKey::from_blob(blob.to_vec())?;
    let _ = session.disconnect(None, "bye", Some("en"));
    Ok(key)
}

/// Manages the app-owned known_hosts file.
#[derive(Debug, Clone)]
pub struct Trust {
    pub path: PathBuf,
}

impl Trust {
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self { path: path.into() }
    }

    /// Records key as trusted for ep (appends; does not dedupe).
    pub fn add(&self, ep: &Endpoint, key: &HostKey) -> Result<(), RemoteError> {
        if let Some(parent) = self.path.parent()
            && !parent.as_os_str().is_empty()
        {
            DirBuilder::new()
                .recursive(true)
                .mode(0o700)
                .create(parent)
                .map_err(|error| RemoteError::message(error.to_string()))?;
        }
        let mut file = OpenOptions::new()
            .create(true)
            .append(true)
            .mode(0o600)
            .open(&self.path)
            .map_err(|error| RemoteError::message(error.to_string()))?;
        file.write_all(key.known_hosts_line(ep).as_bytes())
            .and_then(|()| file.flush())
            .map_err(|error| RemoteError::message(error.to_string()))
    }

    /// Reports whether key is trusted for ep: Ok, Untrusted or HostKeyChanged.
    pub fn check(&self, ep: &Endpoint, key: &HostKey) -> Result<(), RemoteError> {
        check_known_hosts(&self.path, ep, key)
    }

    fn rewrite_without_host(
        &self,
        ep: &Endpoint,
        replacement: Option<&HostKey>,
    ) -> Result<(), RemoteError> {
        let host = normalize_host(ep);
        let existing = match fs::read_to_string(&self.path) {
            Ok(text) => text,
            Err(error) if error.kind() == io::ErrorKind::NotFound => String::new(),
            Err(error) => return Err(RemoteError::message(error.to_string())),
        };
        let mut out = String::new();
        for line in existing.lines() {
            let trimmed = line.trim();
            if trimmed.is_empty() || trimmed.starts_with('#') {
                out.push_str(line);
                out.push('\n');
                continue;
            }
            let field = trimmed.split_whitespace().next().unwrap_or("");
            if field == host {
                continue;
            }
            out.push_str(line);
            out.push('\n');
        }
        if let Some(key) = replacement {
            out.push_str(&key.known_hosts_line(ep));
        }
        if out.is_empty() {
            if fs::remove_file(&self.path).is_err() {
                // Missing file is already the desired state.
            }
            return Ok(());
        }
        if let Some(parent) = self.path.parent()
            && !parent.as_os_str().is_empty()
        {
            DirBuilder::new()
                .recursive(true)
                .mode(0o700)
                .create(parent)
                .map_err(|error| RemoteError::message(error.to_string()))?;
        }
        let mut file = OpenOptions::new()
            .create(true)
            .truncate(true)
            .write(true)
            .mode(0o600)
            .open(&self.path)
            .map_err(|error| RemoteError::message(error.to_string()))?;
        file.write_all(out.as_bytes())
            .and_then(|()| file.flush())
            .map_err(|error| RemoteError::message(error.to_string()))
    }

    /// Replaces any existing host key for ep with key (used for newly-created
    /// managed instances whose provider reuses a previously used IP).
    pub fn replace(&self, ep: &Endpoint, key: &HostKey) -> Result<(), RemoteError> {
        self.rewrite_without_host(ep, Some(key))
    }

    /// Removes all trusted host keys for ep.
    pub fn forget(&self, ep: &Endpoint) -> Result<(), RemoteError> {
        self.rewrite_without_host(ep, None)
    }
}

/// Checks ~/.ssh/known_hosts; advisory only (shown to the user).
pub fn user_known_hosts(ep: &Endpoint, key: &HostKey) -> Result<(), RemoteError> {
    let Some(home) = std::env::var_os("HOME") else {
        return Err(RemoteError::Untrusted);
    };
    check_known_hosts(
        &PathBuf::from(home).join(".ssh").join("known_hosts"),
        ep,
        key,
    )
}

fn check_known_hosts(path: &Path, ep: &Endpoint, key: &HostKey) -> Result<(), RemoteError> {
    if fs::metadata(path).is_err() {
        return Err(RemoteError::Untrusted);
    }
    let session = Session::new().map_err(ssh_error)?;
    let mut known = session.known_hosts().map_err(ssh_error)?;
    known
        .read_file(path, KnownHostFileKind::OpenSSH)
        .map_err(|error| RemoteError::message(error.to_string()))?;
    match known.check_port(&ep.host, ep.port, &key.blob) {
        CheckResult::Match => Ok(()),
        CheckResult::NotFound => Err(RemoteError::Untrusted),
        CheckResult::Mismatch => Err(RemoteError::HostKeyChanged),
        CheckResult::Failure => Err(RemoteError::message("failed to check known_hosts")),
    }
}

fn ssh_error(error: ssh2::Error) -> RemoteError {
    RemoteError::message(error.message().to_string())
}

fn connect_session(ep: &Endpoint, timeout: Duration) -> Result<Session, RemoteError> {
    let addresses = (ep.host.as_str(), ep.port)
        .to_socket_addrs()
        .map_err(|error| RemoteError::message(format!("resolve {}: {error}", ep.addr())))?;
    let mut last_error = None;
    let mut stream = None;
    for address in addresses {
        match TcpStream::connect_timeout(&address, timeout) {
            Ok(connected) => {
                stream = Some(connected);
                break;
            }
            Err(error) => last_error = Some(error),
        }
    }
    let stream = stream.ok_or_else(|| {
        RemoteError::message(format!(
            "connect {}: {}",
            ep.addr(),
            last_error
                .map(|error| error.to_string())
                .unwrap_or_else(|| "no address".into())
        ))
    })?;
    let mut session = Session::new().map_err(ssh_error)?;
    session.set_tcp_stream(stream);
    Ok(session)
}

#[derive(Debug, Clone)]
pub enum AuthMethod {
    Agent,
    KeyFile {
        path: PathBuf,
        encrypted: bool,
    },
    /// Unencrypted private key loaded in memory (used by Android where the
    /// app sandbox path is not passed through file APIs).
    Memory {
        key: String,
    },
}

/// SSH authentication candidates: agent (SSH_AUTH_SOCK) and unencrypted
/// default identity files.
#[derive(Debug, Clone, Default)]
pub struct Auth {
    pub methods: Vec<AuthMethod>,
    pub hint: String,
}

fn openssh_key_encrypted(data: &[u8]) -> bool {
    if let Ok(text) = std::str::from_utf8(data) {
        if text.contains("ENCRYPTED") {
            return true;
        }
        if let (Some(start), Some(end)) = (
            text.find("-----BEGIN OPENSSH PRIVATE KEY-----"),
            text.find("-----END OPENSSH PRIVATE KEY-----"),
        ) && end > start
        {
            let body: String = text[start + 35..end]
                .chars()
                .filter(|c| !c.is_whitespace())
                .collect();
            if let Ok(decoded) = STANDARD.decode(body)
                && decoded.starts_with(b"openssh-key-v1\0")
            {
                let mut offset = b"openssh-key-v1\0".len();
                let mut cipher_ok = false;
                let mut kdf = b"none".as_slice();
                if let Some(_cipher) = read_ssh_string(&decoded, &mut offset) {
                    cipher_ok = true;
                }
                if cipher_ok && let Some(kdf_bytes) = read_ssh_string(&decoded, &mut offset) {
                    kdf = kdf_bytes;
                }
                return kdf != b"none";
            }
        }
        false
    } else {
        false
    }
}

impl Auth {
    /// Discovers agent/default keys and the app-owned `state/ssh/id_*` keys.
    pub fn discover_with_state(state_root: Option<&Path>) -> Self {
        let mut auth = Self::discover();
        if let Some(root) = state_root {
            let ssh_dir = root.join("ssh");
            for name in ["id_ed25519", "id_ecdsa", "id_rsa"] {
                let path = ssh_dir.join(name);
                if let Ok(data) = crate::state::read_secret(&path) {
                    if openssh_key_encrypted(&data) {
                        if auth.hint.is_empty() {
                            auth.hint = format!(
                                "encrypted key state/ssh/{name} skipped; import an unencrypted key"
                            );
                        }
                        continue;
                    }
                    if let Ok(key) = String::from_utf8(data)
                        && !auth.methods.iter().any(
                            |method| matches!(method, AuthMethod::Memory { key: existing } if existing == &key),
                        )
                    {
                        auth.methods.push(AuthMethod::Memory { key });
                    }
                }
            }
        }
        auth
    }

    pub fn discover() -> Self {
        let mut methods = Vec::new();
        let mut hint = String::new();
        if std::env::var_os("SSH_AUTH_SOCK")
            .map(|value| !value.is_empty())
            .unwrap_or(false)
        {
            methods.push(AuthMethod::Agent);
        }
        if let Some(home) = std::env::var_os("HOME") {
            let ssh_dir = PathBuf::from(home).join(".ssh");
            for name in ["id_ed25519", "id_ecdsa", "id_rsa"] {
                let path = ssh_dir.join(name);
                if let Ok(data) = fs::read(&path) {
                    if openssh_key_encrypted(&data) {
                        hint =
                            format!("encrypted key ~/.ssh/{name} skipped; load it with `ssh-add`");
                        continue;
                    }
                    methods.push(AuthMethod::KeyFile {
                        path,
                        encrypted: false,
                    });
                }
            }
        }
        Self { methods, hint }
    }

    fn empty(&self) -> bool {
        self.methods.is_empty()
    }
}

fn authenticate(session: &Session, ep: &Endpoint, auth: &Auth) -> Result<(), RemoteError> {
    let mut attempted = Vec::new();
    let mut last = None;
    for method in &auth.methods {
        match method {
            AuthMethod::Agent => {
                let Ok(mut agent) = session.agent() else {
                    continue;
                };
                if agent.connect().is_err() || agent.list_identities().is_err() {
                    continue;
                }
                let Ok(identities) = agent.identities() else {
                    let _ = agent.disconnect();
                    continue;
                };
                let mut ok = false;
                for identity in identities {
                    attempted.push("agent");
                    if agent.userauth(&ep.user, &identity).is_ok() {
                        ok = true;
                        break;
                    }
                }
                let _ = agent.disconnect();
                if ok {
                    return Ok(());
                }
            }
            AuthMethod::KeyFile { path, .. } => {
                attempted.push("publickey");
                match session.userauth_pubkey_file(&ep.user, None, path, None) {
                    Ok(()) => return Ok(()),
                    Err(error) => last = Some(error),
                }
            }
            AuthMethod::Memory { key } => {
                attempted.push("publickey");
                match session.userauth_pubkey_memory(&ep.user, None, key, None) {
                    Ok(()) => return Ok(()),
                    Err(error) => last = Some(error),
                }
            }
        }
    }
    let detail = last
        .map(|error| error.message().to_string())
        .unwrap_or_else(|| "no identity accepted".into());
    let attempted = if attempted.is_empty() {
        "none".to_string()
    } else {
        attempted.join(",")
    };
    Err(RemoteError::message(format!(
        "SSH authentication failed (attempted {attempted}): {detail}"
    )))
}

/// An authenticated SSH connection.
pub struct Client {
    session: Session,
}

/// Opens an authenticated connection, trusting only keys in trust.
pub fn dial(ep: &Endpoint, trust: &Trust, auth: &Auth) -> Result<Client, RemoteError> {
    if auth.empty() {
        return Err(RemoteError::message(
            "no SSH credentials: start ssh-agent and `ssh-add` your key",
        ));
    }
    let mut session = connect_session(ep, DIAL_TIMEOUT)?;
    session.set_timeout(DIAL_TIMEOUT.as_millis() as u32);
    session.handshake().map_err(ssh_error)?;
    let (blob, _kind) = session
        .host_key()
        .ok_or_else(|| RemoteError::message("server did not present a host key"))?;
    let key = HostKey::from_blob(blob.to_vec())?;
    if let Err(error) = trust.check(ep, &key) {
        let _ = session.disconnect(None, "bye", Some("en"));
        return Err(error);
    }
    authenticate(&session, ep, auth)?;
    session.set_timeout(0);
    Ok(Client { session })
}

impl Client {
    pub fn close(self) -> Result<(), RemoteError> {
        self.session
            .disconnect(None, "bye", Some("en"))
            .map_err(ssh_error)
    }

    /// Runs cmd through the login shell. Returns the remote exit code.
    pub fn run(
        &self,
        cmd: &str,
        stdin: Option<&mut dyn Read>,
        stdout: &mut (dyn Write + Send),
        stderr: &mut (dyn Write + Send),
    ) -> Result<i32, RemoteError> {
        let mut channel = self
            .session
            .channel_session()
            .map_err(|error| RemoteError::message(error.to_string()))?;
        channel
            .handle_extended_data(ExtendedData::Normal)
            .map_err(|error| RemoteError::message(error.to_string()))?;
        channel
            .exec(cmd)
            .map_err(|error| RemoteError::message(error.to_string()))?;
        // Feed stdin before starting the blocking stdout/stderr readers: the
        // libssh2 session serializes reads and writes, so a reader waiting for
        // EOF can block a large stdin write. Our uploads fit the channel window
        // and the remote side consumes stdin before producing output.
        if let Some(input) = stdin {
            let mut buffer = [0u8; 8192];
            loop {
                let n = input
                    .read(&mut buffer)
                    .map_err(|error| RemoteError::message(error.to_string()))?;
                if n == 0 {
                    break;
                }
                channel
                    .write_all(&buffer[..n])
                    .map_err(|error| RemoteError::message(error.to_string()))?;
            }
        }
        channel
            .send_eof()
            .map_err(|error| RemoteError::message(error.to_string()))?;
        let mut stdout_stream = channel.stream(0);
        let mut stderr_stream = channel.stderr();
        let result: Result<(), io::Error> = std::thread::scope(|scope| {
            let out_handle = scope.spawn(|| -> io::Result<()> {
                let mut buffer = [0u8; 8192];
                loop {
                    let n = stdout_stream.read(&mut buffer)?;
                    if n == 0 {
                        return Ok(());
                    }
                    stdout.write_all(&buffer[..n])?;
                    stdout.flush()?;
                }
            });
            let err_handle = scope.spawn(|| -> io::Result<()> {
                let mut buffer = [0u8; 8192];
                loop {
                    let n = stderr_stream.read(&mut buffer)?;
                    if n == 0 {
                        return Ok(());
                    }
                    stderr.write_all(&buffer[..n])?;
                    stderr.flush()?;
                }
            });
            out_handle
                .join()
                .map_err(|_| io::Error::other("stdout thread panicked"))??;
            err_handle
                .join()
                .map_err(|_| io::Error::other("stderr thread panicked"))??;
            Ok(())
        });
        result.map_err(|error| RemoteError::message(error.to_string()))?;
        let _ = channel.wait_close();
        let code = channel
            .exit_status()
            .map_err(|error| RemoteError::message(error.to_string()))?;
        Ok(code)
    }

    /// Runs cmd and returns stdout; a non-zero exit becomes an error with stderr.
    pub fn output(&self, cmd: &str) -> Result<Vec<u8>, RemoteError> {
        let mut out = Vec::new();
        let mut err_out = Vec::new();
        let code = self.run(cmd, None, &mut out, &mut err_out)?;
        if code != 0 {
            let mut message = String::from_utf8_lossy(&err_out).trim().to_string();
            if message.len() > 500 {
                message.truncate(message.floor_char_boundary(500));
                message.push_str("...");
            }
            return Err(RemoteError::message(format!(
                "remote command exited {code}: {message}"
            )));
        }
        Ok(out)
    }
}

/// Returns s as a single POSIX shell word.
pub fn quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}

/// Wraps a shell snippet so it runs as root: directly for root logins,
/// otherwise through non-interactive sudo.
pub fn as_root(use_sudo: bool, script: &str) -> String {
    if use_sudo {
        format!("sudo -n sh -c {}", quote(script))
    } else {
        format!("sh -c {}", quote(script))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn example_key(ed25519: bool) -> HostKey {
        let algorithm = if ed25519 { "ssh-ed25519" } else { "ssh-rsa" };
        let mut blob = Vec::new();
        blob.extend_from_slice(&(algorithm.len() as u32).to_be_bytes());
        blob.extend_from_slice(algorithm.as_bytes());
        if ed25519 {
            blob.extend_from_slice(&32u32.to_be_bytes());
            blob.extend_from_slice(&[7u8; 32]);
        } else {
            blob.extend_from_slice(&3u32.to_be_bytes());
            blob.extend_from_slice(&[1, 2, 3]);
        }
        HostKey::from_blob(blob).unwrap()
    }

    #[test]
    fn unresponsive_ssh_banner_times_out() {
        let listener = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let ep = Endpoint::new("127.0.0.1", listener.local_addr().unwrap().port(), "root");
        // Keep the socket open without sending a banner, with a bounded fallback.
        let (send, recv) = std::sync::mpsc::channel();
        let worker = std::thread::spawn(move || {
            let (_socket, _) = listener.accept().unwrap();
            let _ = recv.recv_timeout(Duration::from_secs(4));
        });
        let start = std::time::Instant::now();
        let result = fetch_host_key_timeout(&ep, Duration::from_millis(120));
        let elapsed = start.elapsed();
        let _ = send.send(());
        worker.join().unwrap();
        assert!(result.is_err());
        assert!(elapsed < Duration::from_secs(3));
    }

    #[test]
    fn quote_and_as_root() {
        assert_eq!(quote("a'b"), "'a'\\''b'");
        assert_eq!(as_root(true, "id -u"), "sudo -n sh -c 'id -u'");
        assert_eq!(as_root(false, "id -u"), "sh -c 'id -u'");
    }

    #[test]
    fn normalize_and_fingerprint() {
        let ep = Endpoint::new("example.com", 22, "root");
        assert_eq!(ep.addr(), "example.com:22");
        assert_eq!(normalize_host(&ep), "example.com");
        let ep = Endpoint::new("example.com", 2222, "root");
        assert_eq!(ep.addr(), "example.com:2222");
        assert_eq!(normalize_host(&ep), "[example.com]:2222");
        let key = example_key(true);
        assert_eq!(key.algorithm, "ssh-ed25519");
        assert!(key.fingerprint.starts_with("SHA256:"));
        assert!(!key.fingerprint.ends_with('='));
    }

    #[test]
    fn trust_add_check_and_changed_key() {
        let temp = tempfile::tempdir().unwrap();
        let trust = Trust::new(temp.path().join("known_hosts"));
        let ep = Endpoint::new("example.com", 2222, "root");
        let key = example_key(true);
        assert_eq!(trust.check(&ep, &key).unwrap_err(), RemoteError::Untrusted);
        trust.add(&ep, &key).unwrap();
        trust.check(&ep, &key).unwrap();
        let content = fs::read_to_string(&trust.path).unwrap();
        assert!(content.starts_with("[example.com]:2222 ssh-ed25519 "));
        assert_eq!(
            trust.check(&ep, &example_key(false)).unwrap_err(),
            RemoteError::HostKeyChanged
        );
        let other = Endpoint::new("example.com", 22, "root");
        assert_eq!(
            trust.check(&other, &key).unwrap_err(),
            RemoteError::Untrusted
        );
    }

    #[test]
    fn auth_discovery_is_harmless() {
        let auth = Auth::discover();
        let _ = auth.empty();
        assert!(auth.hint.is_empty() || auth.hint.contains("ssh-add"));
    }

    #[test]
    fn dial_without_credentials_fails() {
        let ep = Endpoint::new("127.0.0.1", 1, "nobody");
        let trust = Trust::new("/nonexistent/known_hosts");
        let error = match dial(&ep, &trust, &Auth::default()) {
            Err(error) => error,
            Ok(_) => panic!("dial unexpectedly succeeded"),
        };
        assert!(error.to_string().contains("no SSH credentials"));
    }
}
