use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::process::{Command, Output};

fn state_root() -> (tempfile::TempDir, std::path::PathBuf) {
    let temp = tempfile::tempdir().unwrap();
    let base = fs::canonicalize(temp.path()).unwrap();
    let root = base.join("state");
    (temp, root)
}

fn run_cli(root: &std::path::Path, stdin: &str, args: &[&str]) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_easynet-controller"));
    command.arg("--state-dir").arg(root).args(args);
    if stdin.is_empty() {
        command.stdin(std::process::Stdio::null()).output().unwrap()
    } else {
        use std::io::Write;
        let mut child = command
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .spawn()
            .unwrap();
        child
            .stdin
            .as_mut()
            .unwrap()
            .write_all(stdin.as_bytes())
            .unwrap();
        child.wait_with_output().unwrap()
    }
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

#[test]
fn version_and_help() {
    let output = Command::new(env!("CARGO_BIN_EXE_easynet-controller"))
        .arg("--version")
        .output()
        .unwrap();
    assert!(output.status.success());
    assert!(stdout(&output).contains("easynet-controller"));
    let output = Command::new(env!("CARGO_BIN_EXE_easynet-controller"))
        .arg("help")
        .output()
        .unwrap();
    assert!(output.status.success());
    assert!(stdout(&output).contains("server add"));
}

#[test]
fn server_lifecycle() {
    let (_temp, root) = state_root();
    let output = run_cli(&root, "", &["server", "list"]);
    assert!(output.status.success());
    assert!(stdout(&output).contains("no servers yet"));
    let metadata = fs::metadata(&root).unwrap();
    assert_eq!(metadata.permissions().mode() & 0o777, 0o700);

    let output = run_cli(
        &root,
        "",
        &["server", "add", "tokyo", "--host", "vps.example.com"],
    );
    assert!(output.status.success(), "{}", stderr(&output));
    assert!(stdout(&output).contains("server trust tokyo"));

    let output = run_cli(
        &root,
        "",
        &[
            "server",
            "add",
            "osaka",
            "--host",
            "203.0.113.7",
            "--port",
            "2222",
            "--user",
            "ubuntu",
        ],
    );
    assert!(output.status.success(), "{}", stderr(&output));

    let output = run_cli(&root, "", &["server", "list"]);
    let text = stdout(&output);
    assert!(text.contains("tokyo"));
    assert!(text.contains("2222"));
    assert!(text.contains("ubuntu"));

    let output = run_cli(
        &root,
        "",
        &["server", "add", "tokyo", "--host", "other.example.com"],
    );
    assert!(!output.status.success());
    assert!(!stderr(&output).is_empty());

    let output = run_cli(&root, "", &["server", "remove", "tokyo"]);
    assert!(output.status.success());
    assert!(stdout(&output).contains("untouched"));
    let output = run_cli(&root, "", &["server", "list"]);
    assert!(!stdout(&output).contains("tokyo"));
    let output = run_cli(&root, "", &["server", "remove", "tokyo"]);
    assert_eq!(output.status.code(), Some(1));
    assert!(stderr(&output).contains("no server named"));
}

#[test]
fn rejects_bad_input() {
    let (_temp, root) = state_root();
    let cases: [&[&str]; 7] = [
        &["server", "add", "1bad", "--host", "example.com"],
        &["server", "add", "ok"],
        &["server", "add", "ok", "--host", "not a host"],
        &["deploy", "x", "--env", "/tmp/e"],
        &["deploy", "x", "--env", "/tmp/e", "--profile", "prod"],
        &["restart", "x"],
        &["bogus"],
    ];
    for case in cases {
        let output = run_cli(&root, "", case);
        assert!(!output.status.success(), "{case:?} unexpectedly succeeded");
    }
    let output = run_cli(&root, "", &["server", "add", "a", "--host", "example.com"]);
    assert!(output.status.success());
    let output = run_cli(&root, "", &["logs", "a", "x;rm -rf /"]);
    assert!(!output.status.success());
    assert!(stderr(&output).contains("invalid service"));
    let output = run_cli(&root, "", &["logs", "a", "--follow"]);
    assert!(stderr(&output).contains("invalid service"));
    let output = run_cli(&root, "", &["connect", "a"]);
    assert!(!output.status.success());
    assert!(stderr(&output).contains("profile fetch a"));
}

#[test]
fn cost_lifecycle() {
    let (_temp, root) = state_root();
    let output = run_cli(
        &root,
        "",
        &[
            "cost",
            "add",
            "--server",
            "tokyo",
            "--amount",
            "5",
            "--currency",
            "usd",
            "--date",
            "2026-12-17",
            "--note",
            "monthly",
        ],
    );
    assert!(output.status.success(), "{}", stderr(&output));
    assert!(stdout(&output).contains("cost #1 added"));
    let output = run_cli(
        &root,
        "",
        &[
            "cost",
            "add",
            "--server",
            "tokyo",
            "--amount",
            "12.5",
            "--currency",
            "USD",
            "--date",
            "2027-01-17",
        ],
    );
    assert!(output.status.success());
    let output = run_cli(&root, "", &["cost", "list", "--server", "tokyo"]);
    assert!(output.status.success());
    let text = stdout(&output);
    assert!(text.contains("17.50 USD"), "{text}");
    assert!(text.contains("monthly"));
    assert_eq!(
        fs::metadata(root.join("state.db"))
            .unwrap()
            .permissions()
            .mode()
            & 0o777,
        0o600
    );
    let output = run_cli(&root, "", &["cost", "remove", "1"]);
    assert!(output.status.success());
    let output = run_cli(&root, "", &["cost", "list"]);
    assert!(stdout(&output).contains("12.50"));
    assert!(!stdout(&output).contains("monthly"));
}

#[test]
fn backup_list_empty() {
    let (_temp, root) = state_root();
    let output = run_cli(&root, "", &["backup", "list", "tokyo"]);
    assert!(output.status.success());
    assert!(stdout(&output).contains("no backups for tokyo"));
}

#[test]
fn trust_fails_on_unreachable_server() {
    let (_temp, root) = state_root();
    let output = run_cli(
        &root,
        "",
        &[
            "server",
            "add",
            "fake",
            "--host",
            "127.0.0.1",
            "--port",
            "1",
        ],
    );
    assert!(output.status.success());
    // Not a real SSH server: connection fails before prompting.
    let output = run_cli(&root, "n\n", &["server", "trust", "fake"]);
    assert!(!output.status.success());
}
