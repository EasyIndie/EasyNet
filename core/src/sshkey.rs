//! Local SSH key generation for first-run onboarding.

use std::path::Path;

use ssh_key::{Algorithm, LineEnding, PrivateKey};

use crate::state;

pub const PRIVATE_KEY_FILE: &str = "id_ed25519";
pub const PUBLIC_KEY_FILE: &str = "id_ed25519.pub";

/// Generates an unencrypted Ed25519 key pair under `<state>/ssh` (mode 600)
/// and returns the OpenSSH public key line.
pub fn generate_ed25519(root: &Path) -> Result<String, String> {
    let mut rng = ssh_key::rand_core::UnwrapErr(ssh_key::getrandom::SysRng);
    let key = PrivateKey::random(&mut rng, Algorithm::Ed25519)
        .map_err(|e| format!("generate SSH key failed: {e}"))?;
    let private = key
        .to_openssh(LineEnding::LF)
        .map_err(|e| format!("encode SSH private key failed: {e}"))?;
    let public = key
        .public_key()
        .to_openssh()
        .map_err(|e| format!("encode SSH public key failed: {e}"))?;
    let ssh_dir = root.join("ssh");
    state::write_secret(&ssh_dir.join(PRIVATE_KEY_FILE), private.as_bytes())
        .map_err(|e| e.to_string())?;
    state::write_private(
        &ssh_dir.join(PUBLIC_KEY_FILE),
        format!("{public}\n").as_bytes(),
    )
    .map_err(|e| e.to_string())?;
    Ok(public.trim().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generates_valid_openssh_keypair() {
        let dir = std::env::temp_dir().join(format!("easynet-sshkey-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let public = generate_ed25519(&dir).unwrap();
        assert!(public.starts_with("ssh-ed25519 "));
        let secret = std::fs::read_to_string(dir.join("ssh").join(PRIVATE_KEY_FILE)).unwrap();
        assert!(secret.contains("BEGIN OPENSSH PRIVATE KEY"));
        let parsed = PrivateKey::from_openssh(&secret).unwrap();
        assert_eq!(parsed.algorithm(), Algorithm::Ed25519);
        let saved_public = std::fs::read_to_string(dir.join("ssh").join(PUBLIC_KEY_FILE)).unwrap();
        assert_eq!(saved_public.trim(), public);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
