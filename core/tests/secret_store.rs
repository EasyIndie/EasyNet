use std::fs;
use std::os::unix::fs::PermissionsExt;

use easynet_core::{
    cloud, sshkey,
    state::{self, Dirs},
};

#[test]
fn platform_secret_store_encrypts_migrates_and_fails_closed() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("state");
    fs::create_dir_all(&root).unwrap();
    fs::set_permissions(&root, fs::Permissions::from_mode(0o700)).unwrap();
    let dirs = Dirs::resolve(Some(root.to_str().unwrap())).unwrap();

    state::set_secret_key(&[42u8; 32]).unwrap();
    cloud::store_key(&dirs, "vultr", "TEST_SECRET_KEY").unwrap();
    let provider_path = root.join("providers/vultr.key");
    let raw = fs::read(&provider_path).unwrap();
    assert!(raw.starts_with(b"EASYNET-SECRET-V1\n"));
    assert!(!raw.windows(15).any(|window| window == b"TEST_SECRET_KEY"));
    assert_eq!(cloud::load_key(&dirs, "vultr").unwrap(), "TEST_SECRET_KEY");

    let public = sshkey::generate_ed25519(&root).unwrap();
    assert!(public.starts_with("ssh-ed25519 "));
    let private_path = root.join("ssh/id_ed25519");
    assert!(
        fs::read(&private_path)
            .unwrap()
            .starts_with(b"EASYNET-SECRET-V1\n")
    );
    assert!(
        String::from_utf8(state::read_secret(&private_path).unwrap())
            .unwrap()
            .contains("BEGIN OPENSSH PRIVATE KEY")
    );

    // Legacy plaintext files remain readable and are encrypted by migration.
    state::clear_secret_key();
    assert!(cloud::load_key(&dirs, "vultr").is_err());
    let legacy = root.join("providers/vultr.key");
    fs::write(&legacy, b"LEGACY_SECRET\n").unwrap();
    assert_eq!(state::read_secret(&legacy).unwrap(), b"LEGACY_SECRET\n");
    state::set_secret_key(&[42u8; 32]).unwrap();
    assert_eq!(state::migrate_plaintext_secrets(&root).unwrap(), 1);
    assert!(
        fs::read(&legacy)
            .unwrap()
            .starts_with(b"EASYNET-SECRET-V1\n")
    );
    assert_eq!(
        String::from_utf8(state::read_secret(&legacy).unwrap()).unwrap(),
        "LEGACY_SECRET\n"
    );
    state::clear_secret_key();
}
