use std::fmt;
use std::io::Read;

use serde::{Deserialize, Serialize};

use super::scan::validate_strict_json;

pub const MAX_GENERATION: i64 = i64::MAX - 1;
pub const MAX_SNAPSHOT: usize = 1 << 20;
pub const MAX_INPUT: usize = 64 << 10;

/// Fixed public error codes. Raw storage or input errors are never wrapped.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InventoryError {
    Invalid,
    Unsupported,
    UnsafePath,
    Recovery,
    InvalidStore,
    Conflict,
    Refused,
    Storage,
    Busy,
    CommitUnknown,
}

impl InventoryError {
    pub const fn code(self) -> &'static str {
        match self {
            Self::Invalid => "invalid-input",
            Self::Unsupported => "unsupported-platform",
            Self::UnsafePath => "unsafe-state-path",
            Self::Recovery => "recovery-required",
            Self::InvalidStore => "invalid-inventory",
            Self::Conflict => "generation-conflict",
            Self::Refused => "mutation-refused",
            Self::Storage => "storage-failure",
            Self::Busy => "inventory-busy",
            Self::CommitUnknown => "commit-unknown",
        }
    }
}

impl fmt::Display for InventoryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.code())
    }
}

impl std::error::Error for InventoryError {}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Ssh {
    pub host: String,
    pub port: i64,
    pub user: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Privilege {
    pub mode: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub sudo_policy: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Target {
    pub id: String,
    pub kind: String,
    pub ssh: Ssh,
    pub credential_ref: String,
    pub privilege: Privilege,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Snapshot {
    pub schema_version: i64,
    pub generation: i64,
    pub targets: Vec<Target>,
}

fn is_ascii_alpha(b: u8) -> bool {
    b.is_ascii_alphabetic()
}

fn is_identifier_rest(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_' || b == b'-'
}

pub fn valid_id(id: &str) -> bool {
    let bytes = id.as_bytes();
    !bytes.is_empty()
        && bytes.len() <= 64
        && is_ascii_alpha(bytes[0])
        && bytes[1..].iter().all(|&b| is_identifier_rest(b))
}

fn numeric_part(part: &str) -> bool {
    if part.bytes().all(|b| b.is_ascii_digit()) {
        return true;
    }
    let bytes = part.as_bytes();
    bytes.len() >= 3
        && bytes[0] == b'0'
        && (bytes[1] == b'x' || bytes[1] == b'X')
        && bytes[2..].iter().all(|b| b.is_ascii_hexdigit())
}

fn valid_host(host: &str) -> bool {
    let parts: Vec<&str> = host.split('.').collect();
    let all_numeric = parts.iter().all(|p| numeric_part(p));
    if all_numeric {
        if parts.len() != 4 {
            return false;
        }
        for part in parts {
            let bytes = part.as_bytes();
            let valid_octet = bytes == b"0"
                || (!bytes.is_empty()
                    && bytes.len() <= 3
                    && (b'1'..=b'9').contains(&bytes[0])
                    && bytes[1..].iter().all(|b| b.is_ascii_digit()));
            if !valid_octet {
                return false;
            }
            match part.parse::<u16>() {
                Ok(n) if n <= 255 => {}
                _ => return false,
            }
        }
        return true;
    }
    if host.len() > 253 || parts.len() < 2 {
        return false;
    }
    for part in parts {
        let bytes = part.as_bytes();
        if bytes.is_empty() || bytes.len() > 63 {
            return false;
        }
        if !bytes[0].is_ascii_alphanumeric() || !bytes[bytes.len() - 1].is_ascii_alphanumeric() {
            return false;
        }
        if bytes.len() > 2
            && bytes[1..bytes.len() - 1]
                .iter()
                .any(|&b| !(b.is_ascii_alphanumeric() || b == b'-'))
        {
            return false;
        }
    }
    true
}

fn valid_account(user: &str) -> bool {
    let bytes = user.as_bytes();
    !bytes.is_empty()
        && bytes.len() <= 32
        && (bytes[0].is_ascii_lowercase() || bytes[0] == b'_')
        && bytes[1..]
            .iter()
            .all(|&b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'-')
}

fn valid_credential(reference: &str) -> bool {
    let Some(rest) = reference.strip_prefix("cred_") else {
        return false;
    };
    !rest.is_empty()
        && rest.len() <= 64
        && rest
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

impl Target {
    pub fn validate(&self) -> Result<(), InventoryError> {
        if !valid_id(&self.id)
            || self.kind != "ExistingServer"
            || !valid_host(&self.ssh.host)
            || !(1..=65535).contains(&self.ssh.port)
            || !valid_account(&self.ssh.user)
            || !valid_credential(&self.credential_ref)
        {
            return Err(InventoryError::Invalid);
        }
        if self.privilege.mode == "effective-root" && self.privilege.sudo_policy.is_empty() {
            return Ok(());
        }
        if self.privilege.mode == "sudo" && self.privilege.sudo_policy == "noninteractive-root" {
            return Ok(());
        }
        Err(InventoryError::Invalid)
    }
}

fn exact_keys(object: &serde_json::Map<String, serde_json::Value>, keys: &[&str]) -> bool {
    object.len() == keys.len() && keys.iter().all(|key| object.contains_key(*key))
}

pub fn decode_target<R: Read>(reader: R) -> Result<Target, InventoryError> {
    let mut bytes = Vec::new();
    reader
        .take((MAX_INPUT + 1) as u64)
        .read_to_end(&mut bytes)
        .map_err(|_| InventoryError::Invalid)?;
    if bytes.len() > MAX_INPUT {
        return Err(InventoryError::Invalid);
    }
    validate_strict_json(&bytes).map_err(|_| InventoryError::Invalid)?;
    let value: serde_json::Value =
        serde_json::from_slice(&bytes).map_err(|_| InventoryError::Invalid)?;
    let shape = value.as_object().ok_or(InventoryError::Invalid)?;
    if !exact_keys(shape, &["id", "kind", "ssh", "credentialRef", "privilege"]) {
        return Err(InventoryError::Invalid);
    }
    let ssh = shape
        .get("ssh")
        .and_then(|v| v.as_object())
        .ok_or(InventoryError::Invalid)?;
    let privilege = shape
        .get("privilege")
        .and_then(|v| v.as_object())
        .ok_or(InventoryError::Invalid)?;
    if !exact_keys(ssh, &["host", "port", "user"])
        || !(exact_keys(privilege, &["mode"]) || exact_keys(privilege, &["mode", "sudoPolicy"]))
    {
        return Err(InventoryError::Invalid);
    }
    let target: Target =
        serde_json::from_slice::<Target>(&bytes).map_err(|_| InventoryError::Invalid)?;
    if target.privilege.mode == "effective-root" && privilege.len() != 1 {
        return Err(InventoryError::Invalid);
    }
    if target.privilege.mode == "sudo" && privilege.len() != 2 {
        return Err(InventoryError::Invalid);
    }
    target.validate()?;
    Ok(target)
}

impl Snapshot {
    pub fn canonical(&self) -> Result<Vec<u8>, InventoryError> {
        if self.schema_version != 1
            || self.generation < 0
            || self.generation > MAX_GENERATION
            || self.targets.len() > 128
        {
            return Err(InventoryError::Invalid);
        }
        for (index, target) in self.targets.iter().enumerate() {
            target.validate()?;
            if index > 0 && self.targets[index - 1].id >= target.id {
                return Err(InventoryError::Invalid);
            }
        }
        let bytes = serde_json::to_vec(self).map_err(|_| InventoryError::Invalid)?;
        if bytes.len() > MAX_SNAPSHOT {
            return Err(InventoryError::Invalid);
        }
        Ok(bytes)
    }
}

pub(crate) fn decode_snapshot(bytes: &[u8]) -> Result<Snapshot, InventoryError> {
    validate_strict_json(bytes).map_err(|_| InventoryError::InvalidStore)?;
    let snapshot: Snapshot =
        serde_json::from_slice(bytes).map_err(|_| InventoryError::InvalidStore)?;
    let canonical = snapshot
        .canonical()
        .map_err(|_| InventoryError::InvalidStore)?;
    if canonical != bytes {
        return Err(InventoryError::InvalidStore);
    }
    Ok(snapshot)
}

pub(crate) fn change(
    mut snapshot: Snapshot,
    action: &str,
    id: &str,
    target: Target,
    expected: i64,
) -> Result<Snapshot, InventoryError> {
    if !(0..=MAX_GENERATION).contains(&expected) {
        return Err(InventoryError::Invalid);
    }
    if snapshot.generation != expected {
        return Err(InventoryError::Conflict);
    }
    if snapshot.generation == MAX_GENERATION {
        return Err(InventoryError::Refused);
    }
    let position = snapshot.targets.partition_point(|t| t.id.as_str() < id);
    let exists = position < snapshot.targets.len() && snapshot.targets[position].id == id;
    match action {
        "add" => {
            if exists || snapshot.targets.len() == 128 {
                return Err(InventoryError::Refused);
            }
            snapshot.targets.insert(position, target);
        }
        "update" => {
            if !exists || target.id != id || target == snapshot.targets[position] {
                return Err(InventoryError::Refused);
            }
            snapshot.targets[position] = target;
        }
        "remove" => {
            if !exists {
                return Err(InventoryError::Refused);
            }
            snapshot.targets.remove(position);
        }
        _ => return Err(InventoryError::Invalid),
    }
    snapshot.generation += 1;
    Ok(snapshot)
}

#[cfg(test)]
mod tests {
    use super::decode_snapshot;
    use super::*;

    const TARGET_JSON: &str = r#"{"id":"alpha","kind":"ExistingServer","ssh":{"host":"example.com","port":22,"user":"root"},"credentialRef":"cred_demo","privilege":{"mode":"effective-root"}}"#;

    fn example_target() -> Target {
        decode_target(TARGET_JSON.as_bytes()).unwrap()
    }

    #[test]
    fn strict_target() {
        let good = [
            TARGET_JSON.to_string(),
            TARGET_JSON.replace(
                r#""effective-root""#,
                r#""sudo","sudoPolicy":"noninteractive-root""#,
            ),
            TARGET_JSON.replace("example.com", "192.0.2.1"),
            TARGET_JSON.replace("example.com", "a-b.example.com"),
        ];
        for good in good {
            decode_target(good.as_bytes()).unwrap_or_else(|e| panic!("positive: {e}"));
        }
        let bad = [
            "null".to_string(),
            format!("{TARGET_JSON} {{}}"),
            TARGET_JSON.replace(r#""id""#, r#""Id""#),
            TARGET_JSON.replace(r#""host""#, r#""HOST""#),
            TARGET_JSON.replace(r#""credentialRef""#, r#""credentialREF""#),
            TARGET_JSON.replace(r#""id":"alpha""#, r#""id":"alpha","\u0069d":"beta""#),
            TARGET_JSON.replace(
                r#""host":"example.com""#,
                r#""host":"example.com","host":"example.com""#,
            ),
            TARGET_JSON.replace(r#""port":22"#, r#""port":22.0"#),
            TARGET_JSON.replace(r#""port":22"#, r#""port":2.2e1"#),
            TARGET_JSON.replace(r#""port":22"#, r#""port":null"#),
            TARGET_JSON.replace(r#""port":22,"#, ""),
            TARGET_JSON.replace(r#""kind":"ExistingServer""#, r#""kind":"CloudServer""#),
            TARGET_JSON.replace(
                r#""mode":"effective-root""#,
                r#""mode":"effective-root","sudoPolicy":"""#,
            ),
            TARGET_JSON.replace(r#""id":"alpha""#, r#""id":"alpha","secret":"redacted""#),
            TARGET_JSON.replace("example.com", "010.0.0.1"),
            TARGET_JSON.replace("example.com", "0x7f.0.0.1"),
            TARGET_JSON.replace("example.com", "localhost"),
            TARGET_JSON.replace("example.com", "::1"),
            TARGET_JSON.replace("cred_demo", "/private/key"),
            TARGET_JSON.replace("alpha", "alpha\\n"),
        ];
        for (index, bad) in bad.iter().enumerate() {
            assert!(
                decode_target(bad.as_bytes()).is_err(),
                "negative {index} accepted"
            );
        }
        assert!(decode_target(&[0xffu8][..]).is_err());
        let oversized = format!("{}{}", " ".repeat(MAX_INPUT), TARGET_JSON);
        assert_eq!(
            decode_target(oversized.as_bytes()).unwrap_err(),
            InventoryError::Invalid
        );
    }

    #[test]
    fn snapshot_canonical_and_generation() {
        let a = example_target();
        let mut snapshot = Snapshot {
            schema_version: 1,
            generation: 0,
            targets: vec![a.clone()],
        };
        let bytes = snapshot.canonical().unwrap();
        assert_eq!(
            String::from_utf8(bytes.clone()).unwrap(),
            r#"{"schemaVersion":1,"generation":0,"targets":[{"id":"alpha","kind":"ExistingServer","ssh":{"host":"example.com","port":22,"user":"root"},"credentialRef":"cred_demo","privilege":{"mode":"effective-root"}}]}"#
        );
        decode_snapshot(&bytes).unwrap();
        for bad in [
            [b" ".as_slice(), bytes.as_slice()].concat(),
            String::from_utf8(bytes.clone())
                .unwrap()
                .replace(r#""schemaVersion":1"#, r#""schemaVersion":2"#)
                .into_bytes(),
            String::from_utf8(bytes.clone())
                .unwrap()
                .replace(r#""generation":0"#, r#""generation":0.0"#)
                .into_bytes(),
        ] {
            assert!(decode_snapshot(&bad).is_err(), "noncanonical accepted");
        }
        snapshot.generation = MAX_GENERATION;
        assert_eq!(
            change(
                snapshot.clone(),
                "remove",
                &a.id,
                Target {
                    id: String::new(),
                    kind: String::new(),
                    ssh: Ssh {
                        host: String::new(),
                        port: 0,
                        user: String::new()
                    },
                    credential_ref: String::new(),
                    privilege: Privilege {
                        mode: String::new(),
                        sudo_policy: String::new()
                    }
                },
                MAX_GENERATION
            )
            .unwrap_err(),
            InventoryError::Refused
        );
        snapshot.generation = 0;
        let placeholder = Target {
            id: String::new(),
            kind: String::new(),
            ssh: Ssh {
                host: String::new(),
                port: 0,
                user: String::new(),
            },
            credential_ref: String::new(),
            privilege: Privilege {
                mode: String::new(),
                sudo_policy: String::new(),
            },
        };
        assert_eq!(
            change(snapshot.clone(), "remove", &a.id, placeholder.clone(), 1).unwrap_err(),
            InventoryError::Conflict
        );
        assert_eq!(
            change(snapshot.clone(), "update", &a.id, a.clone(), 0).unwrap_err(),
            InventoryError::Refused
        );
        snapshot.targets.push(a);
        assert!(snapshot.canonical().is_err());
    }

    #[test]
    fn host_and_account_validation_edges() {
        let base = TARGET_JSON;
        let valid_hosts = [
            "Example.COM",
            "a.b",
            "my-host.example.co.uk",
            "255.255.255.255",
            "0.0.0.0",
        ];
        for host in valid_hosts {
            let json = base.replace("example.com", host);
            assert!(decode_target(json.as_bytes()).is_ok(), "host {host}");
        }
        let invalid_hosts = [
            "256.0.0.1",
            "1.2.3",
            "1.2.3.4.5",
            "0x7f.0.0.1",
            "010.0.0.1",
            "localhost",
            "-example.com",
            "example-.com",
            "exa_mple.com",
            "example..com",
            "example.com.",
            "::1",
            "example.com:22",
        ];
        for host in invalid_hosts {
            let json = base.replace("example.com", host);
            assert!(decode_target(json.as_bytes()).is_err(), "host {host}");
        }
        let long_user = "a".repeat(33);
        for (user, ok) in [
            ("root", true),
            ("ubuntu", true),
            ("_svc-1", true),
            ("Root", false),
            ("1user", false),
            (long_user.as_str(), false),
            ("bad!user", false),
        ] {
            let json = base.replace(r#""user":"root""#, &format!(r#""user":"{user}""#));
            assert_eq!(decode_target(json.as_bytes()).is_ok(), ok, "user {user}");
        }
        for port in [0i64, 65536, -1] {
            let json = base.replace(r#""port":22"#, &format!(r#""port":{port}"#));
            assert!(decode_target(json.as_bytes()).is_err(), "port {port}");
        }
        let sudo_good = base.replace(
            r#""effective-root""#,
            r#""sudo","sudoPolicy":"noninteractive-root""#,
        );
        assert!(decode_target(sudo_good.as_bytes()).is_ok());
        let sudo_bad = base.replace(r#""effective-root""#, r#""sudo""#);
        assert!(decode_target(sudo_bad.as_bytes()).is_err());
    }
}
