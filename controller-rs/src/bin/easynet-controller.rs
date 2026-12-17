//! EasyNet controller CLI (Rust core). Mirrors the Go v0.1 CLI while the core
//! migrates; state format is shared with the Go implementation.

use std::env;
use std::fmt;
use std::fs;
use std::io::{self, Read, Write};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::Duration;

use easynet_core::backup::{self, BackupError};
use easynet_core::costs::{self, CostError};
use easynet_core::deploy::{self, DeployError};
use easynet_core::engine::{self, Mode, Options, Profile};
use easynet_core::inventory::{self, InventoryError, Privilege, Ssh, Target};
use easynet_core::remote::{self, Auth, Client, Endpoint, RemoteError, Trust};
use easynet_core::state::{self, Dirs, StateError};

const USAGE: &str = "usage: easynet-controller [--state-dir DIR] COMMAND

Servers
  server add NAME --host HOST [--port 22] [--user root]
  server list
  server remove NAME
  server trust NAME [--fingerprint SHA256:...] [--yes]
  server check NAME                 read-only preflight

Deploy and operate (runs the EasyNet Bash tool on the server as root)
  deploy NAME --env FILE --profile compat|balanced|strict [--source DIR] [--yes]
  status NAME
  logs NAME [SERVICE]
  restart NAME SERVICE|all

Client
  profile fetch NAME                fetch generated client configs
  connect NAME [--engine sing-box] [--port 7890]

Operations (v0.4)
  backup create NAME
  backup list NAME
  backup restore NAME [ARCHIVE|latest] [--source DIR] [--yes]
  cost add --server NAME --amount N --currency USD [--date YYYY-MM-DD] [--note TEXT]
  cost list [--server NAME]
  cost remove ID

State defaults to ~/Library/Application Support/EasyNet (override: $EASYNET_HOME).
";

#[derive(Debug)]
enum AppError {
    Usage(String),
    Message(String),
}

impl AppError {
    fn message(message: impl Into<String>) -> Self {
        Self::Message(message.into())
    }
}

impl fmt::Display for AppError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Usage(message) | Self::Message(message) => f.write_str(message),
        }
    }
}

impl From<InventoryError> for AppError {
    fn from(error: InventoryError) -> Self {
        Self::Message(describe_inventory(error))
    }
}

impl From<StateError> for AppError {
    fn from(error: StateError) -> Self {
        Self::Message(error.to_string())
    }
}

impl From<DeployError> for AppError {
    fn from(error: DeployError) -> Self {
        Self::Message(error.to_string())
    }
}

impl From<BackupError> for AppError {
    fn from(error: BackupError) -> Self {
        Self::Message(error.to_string())
    }
}

impl From<CostError> for AppError {
    fn from(error: CostError) -> Self {
        Self::Message(error.to_string())
    }
}

impl From<RemoteError> for AppError {
    fn from(error: RemoteError) -> Self {
        Self::Message(error.to_string())
    }
}

impl From<engine::EngineError> for AppError {
    fn from(error: engine::EngineError) -> Self {
        Self::Message(error.to_string())
    }
}

impl From<io::Error> for AppError {
    fn from(error: io::Error) -> Self {
        Self::Message(error.to_string())
    }
}

fn describe_inventory(error: InventoryError) -> String {
    match error {
        InventoryError::Unsupported => {
            "the local inventory currently supports macOS (arm64/Intel) only".into()
        }
        InventoryError::UnsafePath => {
            "state directory permissions are unsafe (must be yours, mode 700, no ACLs, no symlinks)"
                .into()
        }
        InventoryError::Conflict | InventoryError::Busy => {
            "inventory was changed by another process; retry".into()
        }
        InventoryError::Refused => "already exists".into(),
        other => format!("inventory: {other}"),
    }
}

fn usage(message: impl Into<String>) -> AppError {
    AppError::Usage(message.into())
}

fn app_version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

struct App {
    dirs: Dirs,
}

impl App {
    fn snapshot(&self) -> Result<inventory::Snapshot, AppError> {
        let path = self.dirs.inventory();
        match fs::symlink_metadata(&path) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                self.dirs.ensure_root()?;
                Ok(inventory::init(&path)?)
            }
            _ => Ok(inventory::list(&path)?),
        }
    }

    fn server(&self, name: &str) -> Result<Target, AppError> {
        let snapshot = self.snapshot()?;
        snapshot
            .targets
            .into_iter()
            .find(|target| target.id == name)
            .ok_or_else(|| {
                AppError::message(format!("no server named {name:?} (see `server list`)"))
            })
    }

    fn server_add(&self, args: &[String]) -> Result<(), AppError> {
        let name = leading_name(args, "server add")?;
        let mut host = String::new();
        let mut port: i64 = 22;
        let mut user = String::from("root");
        let mut index = 1;
        while index < args.len() {
            match args[index].as_str() {
                "--host" => {
                    host = next_value(args, &mut index, "--host")?;
                }
                "--port" => {
                    port = next_value(args, &mut index, "--port")?
                        .parse()
                        .map_err(|_| usage("server add: invalid port"))?;
                }
                "--user" => {
                    user = next_value(args, &mut index, "--user")?;
                }
                other => return Err(usage(format!("server add: unknown argument {other}"))),
            }
            index += 1;
        }
        if host.is_empty() {
            return Err(usage("server add NAME --host HOST [--port N] [--user U]"));
        }
        let target = Target {
            id: name.clone(),
            kind: "ExistingServer".into(),
            ssh: Ssh {
                host,
                port,
                user: user.clone(),
            },
            credential_ref: "cred_agent".into(),
            privilege: if user == "root" {
                Privilege {
                    mode: "effective-root".into(),
                    sudo_policy: String::new(),
                }
            } else {
                Privilege {
                    mode: "sudo".into(),
                    sudo_policy: "noninteractive-root".into(),
                }
            },
        };
        target.validate().map_err(|_| {
            AppError::message(
                "invalid server: HOST must be a DNS name or IPv4 address, port 1-65535, USER a POSIX login name",
            )
        })?;
        let snapshot = self.snapshot()?;
        inventory::mutate(
            &self.dirs.inventory(),
            "add",
            &name,
            target.clone(),
            snapshot.generation,
        )?;
        println!(
            "added {} ({}@{}:{})\nnext: easynet-controller server trust {}",
            name, target.ssh.user, target.ssh.host, target.ssh.port, name
        );
        Ok(())
    }

    fn server_list(&self, args: &[String]) -> Result<(), AppError> {
        if !args.is_empty() {
            return Err(usage("server list takes no arguments"));
        }
        let snapshot = self.snapshot()?;
        if snapshot.targets.is_empty() {
            println!("no servers yet: easynet-controller server add NAME --host HOST");
            return Ok(());
        }
        println!("NAME\tHOST\tPORT\tUSER\tPROFILE");
        for target in &snapshot.targets {
            let profile = Profile::new(self.dirs.profile(&target.id));
            let profile_state = if profile.has(engine::Format::SingBox) {
                "fetched"
            } else {
                "-"
            };
            println!(
                "{}\t{}\t{}\t{}\t{}",
                target.id, target.ssh.host, target.ssh.port, target.ssh.user, profile_state
            );
        }
        Ok(())
    }

    fn server_remove(&self, args: &[String]) -> Result<(), AppError> {
        let name = leading_name(args, "server remove")?;
        if args.len() > 1 {
            return Err(usage("server remove NAME"));
        }
        self.server(&name)?;
        let snapshot = self.snapshot()?;
        inventory::mutate(
            &self.dirs.inventory(),
            "remove",
            &name,
            empty_target(),
            snapshot.generation,
        )?;
        println!("removed {name} from the inventory (the server itself is untouched)");
        Ok(())
    }

    fn trust(&self) -> Trust {
        Trust::new(self.dirs.known_hosts())
    }

    fn server_trust(&self, args: &[String]) -> Result<(), AppError> {
        let name = leading_name(args, "server trust")?;
        let mut want = None;
        let mut yes = false;
        let mut index = 1;
        while index < args.len() {
            match args[index].as_str() {
                "--fingerprint" => {
                    want = Some(next_value(args, &mut index, "--fingerprint")?);
                }
                "--yes" => yes = true,
                other => return Err(usage(format!("server trust: unknown argument {other}"))),
            }
            index += 1;
        }
        let target = self.server(&name)?;
        let ep = endpoint(&target);
        let key = remote::fetch_host_key(&ep).map_err(|error| {
            AppError::message(format!(
                "could not read host key from {}: {error}",
                ep.addr()
            ))
        })?;
        let fingerprint = &key.fingerprint;
        match self.trust().check(&ep, &key) {
            Ok(()) => {
                println!(
                    "{name} is already trusted ({} {fingerprint})",
                    key.algorithm
                );
                return Ok(());
            }
            Err(RemoteError::HostKeyChanged) => {
                return Err(AppError::message(format!(
                    "{}\nserver now presents {} {fingerprint}. If the VPS was rebuilt, remove its line from {} and trust again",
                    RemoteError::HostKeyChanged,
                    key.algorithm,
                    self.dirs.known_hosts().display()
                )));
            }
            Err(RemoteError::Untrusted) => {}
            Err(error) => return Err(AppError::from(error)),
        }
        println!(
            "{name} ({}) presents host key:\n  {} {fingerprint}",
            ep.addr(),
            key.algorithm
        );
        match remote::user_known_hosts(&ep, &key) {
            Ok(()) => println!("  matches your ~/.ssh/known_hosts"),
            Err(RemoteError::HostKeyChanged) => {
                println!("  WARNING: differs from the key in your ~/.ssh/known_hosts")
            }
            _ => {
                println!("  not in ~/.ssh/known_hosts; compare it with your VPS provider's console")
            }
        }
        if let Some(expected) = want {
            if expected != *fingerprint {
                return Err(AppError::message(format!(
                    "fingerprint mismatch: expected {expected}, server presents {fingerprint}"
                )));
            }
        } else if !yes && !confirm("Trust this key?") {
            return Err(AppError::message("not trusted"));
        }
        self.dirs.ensure_root()?;
        self.trust().add(&ep, &key)?;
        println!("trusted. next: easynet-controller server check {name}");
        Ok(())
    }

    fn dial(&self, target: &Target) -> Result<Client, AppError> {
        let auth = Auth::discover_with_state(Some(&self.dirs.root));
        let hint = auth.hint.clone();
        match remote::dial(&endpoint(target), &self.trust(), &auth) {
            Ok(client) => Ok(client),
            Err(error) => {
                if !hint.is_empty()
                    && !matches!(error, RemoteError::Untrusted | RemoteError::HostKeyChanged)
                {
                    Err(AppError::message(format!("{error} ({hint})")))
                } else {
                    Err(AppError::from(error))
                }
            }
        }
    }

    fn preflight(&self, client: &Client) -> Result<Vec<deploy::Finding>, AppError> {
        let command = format!("sh -c {}", remote::quote(deploy::PREFLIGHT_CMD));
        let out = client.output(&command)?;
        Ok(deploy::evaluate(&out))
    }

    fn print_findings(&self, findings: &[deploy::Finding]) {
        for finding in findings {
            println!(
                "  {}\t{}\t{}",
                finding.status.to_uppercase(),
                finding.name,
                finding.detail
            );
        }
    }

    fn server_check(&self, args: &[String]) -> Result<(), AppError> {
        let name = leading_name(args, "server check")?;
        if args.len() > 1 {
            return Err(usage("server check NAME"));
        }
        let target = self.server(&name)?;
        let client = self.dial(&target)?;
        let findings = self.preflight(&client)?;
        let _ = client.close();
        println!("preflight for {name} (read-only):");
        self.print_findings(&findings);
        if deploy::blocking(&findings) {
            return Err(AppError::message("server is not ready for deployment"));
        }
        Ok(())
    }

    fn deploy(&self, args: &[String]) -> Result<(), AppError> {
        let name = leading_name(args, "deploy")?;
        let mut env_path = None;
        let mut profile_name = None;
        let mut source = None;
        let mut yes = false;
        let mut index = 1;
        while index < args.len() {
            match args[index].as_str() {
                "--env" => env_path = Some(next_value(args, &mut index, "--env")?),
                "--profile" => profile_name = Some(next_value(args, &mut index, "--profile")?),
                "--source" => source = Some(next_value(args, &mut index, "--source")?),
                "--yes" => yes = true,
                other => return Err(usage(format!("deploy: unknown argument {other}"))),
            }
            index += 1;
        }
        let (Some(env_path), Some(profile_name)) = (env_path, profile_name) else {
            return Err(usage(
                "deploy NAME --env FILE --profile compat|balanced|strict [--source DIR] [--yes]",
            ));
        };
        if !deploy::valid_profile(&profile_name) {
            return Err(usage(
                "deploy NAME --env FILE --profile compat|balanced|strict [--source DIR] [--yes]",
            ));
        }
        let target = self.server(&name)?;
        let env_file = deploy::read_env(&PathBuf::from(&env_path))?;
        let root = if let Some(source) = source {
            PathBuf::from(source)
        } else {
            deploy::find_source(&env::current_dir().map_err(|e| AppError::message(e.to_string()))?)?
        };
        if fs::metadata(root.join("scripts").join("deploy.sh")).is_err() {
            return Err(AppError::message(format!(
                "{} does not contain scripts/deploy.sh",
                root.display()
            )));
        }
        let archive = deploy::bundle(&root)?;
        let client = self.dial(&target)?;
        let findings = self.preflight(&client)?;
        self.print_findings(&findings);
        if deploy::blocking(&findings) {
            let _ = client.close();
            return Err(AppError::message(
                "preflight failed; nothing was changed on the server",
            ));
        }
        println!(
            "\nPlan for {} ({}@{}):\n  profile       {}\n  source        {} (rev {}, {} KB bundle)\n  env keys      {}\n  1. replace {}/scripts with the bundle\n  2. write {}/.env (mode 600, previous kept as .env.prev)\n  3. run scripts/deploy.sh as root via \"easynet deploy\" (installs packages, services, firewall rules; log kept on the server)\n  4. fetch generated client configs into {}",
            name,
            target.ssh.user,
            endpoint(&target).addr(),
            profile_name,
            root.display(),
            deploy::revision(&root),
            archive.len() / 1024,
            env_file.keys().join(" "),
            deploy::INSTALL_DIR,
            deploy::INSTALL_DIR,
            self.dirs.profile(&name).display()
        );
        if !yes && !confirm("Apply this plan?") {
            let _ = client.close();
            return Err(AppError::message(
                "cancelled; nothing was changed on the server",
            ));
        }
        let sudo = target.privilege.mode == "sudo";
        self.run_quiet(
            &client,
            &remote::as_root(sudo, &deploy::upload_scripts_cmd()),
            Some(&archive),
            "upload scripts",
        )?;
        let env_content = env_file.with_profile(&profile_name);
        self.run_quiet(
            &client,
            &remote::as_root(sudo, &deploy::upload_env_cmd()),
            Some(&env_content),
            "upload .env",
        )?;
        println!("running deploy.sh on the server ...");
        let mut stdout = io::stdout();
        let mut stderr = io::stderr();
        let code = client
            .run(
                &remote::as_root(sudo, &deploy::run_deploy_cmd()),
                None,
                &mut stdout,
                &mut stderr,
            )
            .map_err(|error| {
                AppError::message(format!(
                    "connection lost during deploy ({error}); deploy.sh may still be running. Check with: easynet-controller status {name}"
                ))
            })?;
        if code != 0 {
            let _ = client.close();
            return Err(AppError::message(format!(
                "deploy.sh exited with {code}; see the output above"
            )));
        }
        println!("deploy finished.");
        self.fetch_profile(&client, &target)?;
        let _ = client.close();
        Ok(())
    }

    fn run_quiet(
        &self,
        client: &Client,
        command: &str,
        stdin: Option<&[u8]>,
        what: &str,
    ) -> Result<(), AppError> {
        let mut out = io::sink();
        let mut err = Vec::new();
        let mut reader = stdin.map(|bytes| bytes as &[u8]);
        let code = client
            .run(
                command,
                reader.as_mut().map(|r| r as &mut dyn Read),
                &mut out,
                &mut err,
            )
            .map_err(|error| AppError::message(format!("{what}: {error}")))?;
        if code != 0 {
            return Err(AppError::message(format!(
                "{what} failed (exit {code}): {}",
                String::from_utf8_lossy(&err).trim()
            )));
        }
        Ok(())
    }

    fn fetch_profile(&self, client: &Client, target: &Target) -> Result<(), AppError> {
        let sudo = target.privilege.mode == "sudo";
        let env_out = client.output(&remote::as_root(
            sudo,
            &format!("cat {}/.env 2>/dev/null || true", deploy::INSTALL_DIR),
        ))?;
        let web_root = deploy::parse_env(&env_out).web_root();
        let dir = self.dirs.profile(&target.id);
        let mut got = Vec::new();
        for format in deploy::CLIENT_FORMATS {
            let mut out = Vec::new();
            let mut err = Vec::new();
            let code = client.run(
                &remote::as_root(sudo, &deploy::fetch_cmd(&web_root, format)),
                None,
                &mut out,
                &mut err,
            )?;
            let path = dir.join(format);
            if code == 3 {
                let _ = fs::remove_file(&path);
                continue;
            }
            if code != 0 {
                return Err(AppError::message(format!(
                    "fetch {format} failed (exit {code}): {}",
                    String::from_utf8_lossy(&err).trim()
                )));
            }
            state::write_private(&path, &out)?;
            got.push(format);
        }
        if got.is_empty() {
            return Err(AppError::message(format!(
                "no client configs found in {web_root} on the server; has deploy completed?"
            )));
        }
        println!(
            "fetched {} into {}\nnext: easynet-controller connect {}",
            got.join(", "),
            dir.display(),
            target.id
        );
        Ok(())
    }

    fn profile_fetch(&self, args: &[String]) -> Result<(), AppError> {
        let name = leading_name(args, "profile fetch")?;
        if args.len() > 1 {
            return Err(usage("profile fetch NAME"));
        }
        let target = self.server(&name)?;
        self.dirs.ensure_root()?;
        let client = self.dial(&target)?;
        let result = self.fetch_profile(&client, &target);
        let _ = client.close();
        result
    }

    fn connect(&self, args: &[String]) -> Result<(), AppError> {
        let name = leading_name(args, "connect")?;
        let mut engine_name = engine::DEFAULT.to_string();
        let mut port: u16 = 7890;
        let mut index = 1;
        while index < args.len() {
            match args[index].as_str() {
                "--engine" => engine_name = next_value(args, &mut index, "--engine")?,
                "--port" => {
                    port = next_value(args, &mut index, "--port")?
                        .parse()
                        .map_err(|_| usage("connect: invalid port"))?
                }
                other => return Err(usage(format!("connect: unknown argument {other}"))),
            }
            index += 1;
        }
        if port == 0 {
            return Err(usage("connect NAME [--engine sing-box] [--port 7890]"));
        }
        self.server(&name)?;
        let engine = engine::get(&engine_name)?;
        let profile = Profile::new(self.dirs.profile(&name));
        if !profile.has(engine.input()) {
            return Err(AppError::message(format!(
                "no {} config for {name}; run: easynet-controller profile fetch {name}",
                engine.input()
            )));
        }
        let source = fs::read(profile.path(engine.input()))?;
        let config = engine.prepare(
            &source,
            Options {
                listen_port: port,
                mode: Mode::Proxy,
            },
        )?;
        let run_path = profile.dir.join(format!("run-{}.json", engine.name()));
        state::write_private(&run_path, &config)?;
        engine.check(&run_path)?;
        println!(
            "{} running: HTTP/SOCKS5 proxy on 127.0.0.1:{port} (Ctrl-C to stop)",
            engine.name()
        );
        let cancel = engine::CancelToken::new();
        let watcher_cancel = cancel.clone();
        thread::spawn(move || {
            while !watcher_cancel.is_cancelled() {
                if INTERRUPTED.load(Ordering::SeqCst) {
                    watcher_cancel.cancel();
                    break;
                }
                thread::sleep(Duration::from_millis(50));
            }
        });
        let mut stdout = io::stdout();
        let mut stderr = io::stderr();
        engine.run(&run_path, &mut stdout, &mut stderr, &cancel)?;
        Ok(())
    }

    fn backup_create(&self, args: &[String]) -> Result<(), AppError> {
        let name = leading_name(args, "backup create")?;
        if args.len() > 1 {
            return Err(usage("backup create NAME"));
        }
        let target = self.server(&name)?;
        let client = self.dial(&target)?;
        let sudo = target.privilege.mode == "sudo";
        let result = backup::create(&client, &self.dirs, &name, &target.ssh.host, sudo);
        let _ = client.close();
        let manifest = result?;
        let manifest_path = self
            .dirs
            .root
            .join("backups")
            .join(&name)
            .join(manifest.archive.trim_end_matches(".tar.gz").to_string() + ".json");
        println!(
            "backup created for {name}
  archive: {}
  size: {} bytes
  sha256: {}
  env keys: {}
  manifest: {}",
            self.dirs
                .root
                .join("backups")
                .join(&name)
                .join(&manifest.archive)
                .display(),
            manifest.size,
            manifest.sha256,
            if manifest.env_keys.is_empty() {
                "-".to_string()
            } else {
                manifest.env_keys.join(" ")
            },
            manifest_path.display()
        );
        Ok(())
    }

    fn backup_list(&self, args: &[String]) -> Result<(), AppError> {
        let name = leading_name(args, "backup list")?;
        if args.len() > 1 {
            return Err(usage("backup list NAME"));
        }
        let manifests = backup::backup_list(&self.dirs, &name)?;
        if manifests.is_empty() {
            println!("no backups for {name}");
            return Ok(());
        }
        println!("ARCHIVE	CREATED_UNIX	SIZE	SHA256	ENV_KEYS");
        for (_, manifest) in manifests {
            println!(
                "{}	{}	{}	{}	{}",
                manifest.archive,
                manifest.created_unix,
                manifest.size,
                &manifest.sha256[..manifest.sha256.len().min(12)],
                manifest.env_keys.join(",")
            );
        }
        Ok(())
    }

    fn backup_restore(&self, args: &[String]) -> Result<(), AppError> {
        let name = leading_name(args, "backup restore")?;
        let mut archive_arg: Option<String> = None;
        let mut source: Option<String> = None;
        let mut yes = false;
        let mut index = 1;
        while index < args.len() {
            match args[index].as_str() {
                "--source" => source = Some(next_value(args, &mut index, "--source")?),
                "--yes" => yes = true,
                other if other.starts_with('-') => {
                    return Err(usage(format!("backup restore: unknown argument {other}")));
                }
                other => {
                    if archive_arg.is_some() {
                        return Err(usage(
                            "backup restore NAME [ARCHIVE|latest] [--source DIR] [--yes]",
                        ));
                    }
                    archive_arg = Some(other.to_string());
                }
            }
            index += 1;
        }
        let backup_dir = self.dirs.root.join("backups").join(&name);
        let archive_path = match archive_arg.as_deref() {
            None | Some("latest") => {
                let manifests = backup::backup_list(&self.dirs, &name)?;
                let Some((_, latest)) = manifests.last() else {
                    return Err(AppError::message(format!(
                        "no backups for {name}; run backup create {name}"
                    )));
                };
                backup_dir.join(&latest.archive)
            }
            Some(value) => {
                let direct = PathBuf::from(value);
                if direct.is_file() {
                    direct
                } else if backup_dir.join(value).is_file() {
                    backup_dir.join(value)
                } else {
                    return Err(AppError::message(format!(
                        "backup archive not found: {value}"
                    )));
                }
            }
        };
        let target = self.server(&name)?;
        let manifest = backup::verify_backup(&self.dirs, &name, &archive_path)?;
        let root = if let Some(source) = source {
            PathBuf::from(source)
        } else {
            deploy::find_source(&env::current_dir().map_err(|e| AppError::message(e.to_string()))?)?
        };
        if fs::metadata(root.join("scripts").join("deploy.sh")).is_err() {
            return Err(AppError::message(format!(
                "{} does not contain scripts/deploy.sh",
                root.display()
            )));
        }
        println!(
            "restore plan for {name} ({}):
  archive: {}
  sha256: {}
  source: {}
  this overwrites /opt/easynet/.env, /var/lib/easynet, /etc/ssl/easynet-edge and /root/.acme.sh on the server, then runs deploy",
            endpoint(&target).addr(),
            archive_path.display(),
            manifest.as_ref().map(|m| m.sha256.as_str()).unwrap_or("(unverified archive)"),
            root.display()
        );
        if !yes && !confirm("Apply this restore?") {
            return Err(AppError::message(
                "cancelled; nothing was changed on the server",
            ));
        }
        let client = self.dial(&target)?;
        let sudo = target.privilege.mode == "sudo";
        let mut stdout = io::stdout();
        let mut stderr = io::stderr();
        let result = backup::restore(
            &client,
            &self.dirs,
            &name,
            &archive_path,
            &root,
            sudo,
            &mut stdout,
            &mut stderr,
        );
        if let Err(error) = result {
            let _ = client.close();
            return Err(AppError::from(error));
        }
        println!("restore deploy finished; fetching client configs ...");
        let fetched = self.fetch_profile(&client, &target);
        let _ = client.close();
        fetched
    }

    fn cost_add(&self, args: &[String]) -> Result<(), AppError> {
        let mut server = None;
        let mut amount = None;
        let mut currency = None;
        let mut date = None;
        let mut note = String::new();
        let mut index = 0;
        while index < args.len() {
            match args[index].as_str() {
                "--server" => server = Some(next_value(args, &mut index, "--server")?),
                "--amount" => amount = Some(next_value(args, &mut index, "--amount")?),
                "--currency" => currency = Some(next_value(args, &mut index, "--currency")?),
                "--date" => date = Some(next_value(args, &mut index, "--date")?),
                "--note" => note = next_value(args, &mut index, "--note")?,
                other => return Err(usage(format!("cost add: unknown argument {other}"))),
            }
            index += 1;
        }
        let (Some(server), Some(amount), Some(currency)) = (server, amount, currency) else {
            return Err(usage(
                "cost add --server NAME --amount N --currency USD [--date YYYY-MM-DD] [--note TEXT]",
            ));
        };
        let date = date.unwrap_or_else(today);
        let entry = costs::add(&self.dirs.root, &server, &amount, &currency, &date, &note)?;
        println!(
            "cost #{} added: {} {} {} {} {}",
            entry.id, entry.date, entry.server, entry.amount, entry.currency, entry.note
        );
        Ok(())
    }

    fn cost_list(&self, args: &[String]) -> Result<(), AppError> {
        let mut server = None;
        let mut index = 0;
        while index < args.len() {
            match args[index].as_str() {
                "--server" => server = Some(next_value(args, &mut index, "--server")?),
                other => return Err(usage(format!("cost list: unknown argument {other}"))),
            }
            index += 1;
        }
        let entries = costs::list(&self.dirs.root, server.as_deref())?;
        if entries.is_empty() {
            println!("no cost records");
            return Ok(());
        }
        println!("ID	DATE	SERVER	AMOUNT	CURRENCY	NOTE");
        for entry in &entries {
            println!(
                "{}	{}	{}	{}	{}	{}",
                entry.id, entry.date, entry.server, entry.amount, entry.currency, entry.note
            );
        }
        let totals = costs::totals(&entries)?;
        let summary: Vec<String> = totals
            .into_iter()
            .map(|(currency, value)| format!("{} {}", costs::format_amount(value), currency))
            .collect();
        println!("total: {}", summary.join(", "));
        Ok(())
    }

    fn cost_remove(&self, args: &[String]) -> Result<(), AppError> {
        if args.len() != 1 {
            return Err(usage("cost remove ID"));
        }
        let id: u64 = args[0]
            .parse()
            .map_err(|_| usage("cost remove ID: ID must be a number"))?;
        let removed = costs::remove(&self.dirs.root, id)?;
        println!(
            "cost #{} removed: {} {} {} {}",
            removed.id, removed.date, removed.server, removed.amount, removed.currency
        );
        Ok(())
    }

    fn ops(&self, cmd: &str, args: &[String]) -> Result<(), AppError> {
        let name = leading_name(args, cmd)?;
        let extra = &args[1..];
        match cmd {
            "status" if extra.is_empty() => {}
            "logs" if extra.len() <= 1 => {}
            "restart" if extra.len() == 1 => {}
            _ => {
                return Err(usage(
                    "status NAME | logs NAME [SERVICE] | restart NAME SERVICE|all",
                ));
            }
        }
        for service in extra {
            if !valid_service_name(service) {
                return Err(AppError::message(format!(
                    "invalid service name {service:?}"
                )));
            }
        }
        let target = self.server(&name)?;
        let client = self.dial(&target)?;
        let sudo = target.privilege.mode == "sudo";
        let mut command_args: Vec<&str> = vec![cmd];
        command_args.extend(extra.iter().map(String::as_str));
        let command = remote::as_root(sudo, &deploy::easynet_cmd(&command_args));
        let mut stdout = io::stdout();
        let mut stderr = io::stderr();
        let code = client.run(&command, None, &mut stdout, &mut stderr)?;
        let _ = client.close();
        if code != 0 {
            return Err(AppError::message(format!(
                "easynet {cmd} exited with {code}"
            )));
        }
        Ok(())
    }
}

fn today() -> String {
    std::process::Command::new("date")
        .arg("+%F")
        .output()
        .ok()
        .and_then(|output| String::from_utf8(output.stdout).ok())
        .map(|text| text.trim().to_string())
        .filter(|text| !text.is_empty())
        .unwrap_or_else(|| "1970-01-01".into())
}

fn empty_target() -> Target {
    Target {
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
    }
}

fn leading_name(args: &[String], command: &str) -> Result<String, AppError> {
    let Some(name) = args.first() else {
        return Err(usage(format!("{command}: missing server NAME")));
    };
    if name.starts_with('-') || !inventory::valid_id(name) {
        return Err(usage(
            "invalid NAME (letters, digits, - and _; must start with a letter)",
        ));
    }
    Ok(name.clone())
}

fn next_value(args: &[String], index: &mut usize, flag: &str) -> Result<String, AppError> {
    *index += 1;
    args.get(*index)
        .cloned()
        .ok_or_else(|| usage(format!("{flag}: missing value")))
}

fn endpoint(target: &Target) -> Endpoint {
    Endpoint {
        host: target.ssh.host.clone(),
        port: target.ssh.port as u16,
        user: target.ssh.user.clone(),
    }
}

fn valid_service_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 64
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'@' | b'.' | b'_' | b'-'))
}

fn confirm(question: &str) -> bool {
    print!("{question} [y/N] ");
    let _ = io::stdout().flush();
    let mut line = String::new();
    if io::stdin().read_line(&mut line).is_err() {
        return false;
    }
    matches!(line.trim().to_ascii_lowercase().as_str(), "y" | "yes")
}

fn run(args: Vec<String>) -> Result<(), AppError> {
    if args.len() == 1 && (args[0] == "--version" || args[0] == "version") {
        println!("easynet-controller {}", app_version());
        return Ok(());
    }
    let mut args = args;
    let state_flag = if args.len() >= 2 && args[0] == "--state-dir" {
        let flag = args[1].clone();
        args.drain(..2);
        Some(flag)
    } else {
        None
    };
    if args.is_empty() || matches!(args[0].as_str(), "help" | "-h" | "--help") {
        print!("{USAGE}");
        return Ok(());
    }
    let dirs = Dirs::resolve(state_flag.as_deref())?;
    let app = App { dirs };
    let cmd = args[0].clone();
    let rest = &args[1..];
    let (sub, rest) =
        if matches!(cmd.as_str(), "server" | "profile" | "backup" | "cost") && !rest.is_empty() {
            (rest[0].clone(), &rest[1..])
        } else {
            (String::new(), rest)
        };
    match (cmd.as_str(), sub.as_str()) {
        ("server", "add") => app.server_add(rest),
        ("server", "list") => app.server_list(rest),
        ("server", "remove") => app.server_remove(rest),
        ("server", "trust") => app.server_trust(rest),
        ("server", "check") => app.server_check(rest),
        ("deploy", "") => app.deploy(rest),
        ("status", "") => app.ops("status", rest),
        ("logs", "") => app.ops("logs", rest),
        ("restart", "") => app.ops("restart", rest),
        ("profile", "fetch") => app.profile_fetch(rest),
        ("connect", "") => app.connect(rest),
        ("backup", "create") => app.backup_create(rest),
        ("backup", "list") => app.backup_list(rest),
        ("backup", "restore") => app.backup_restore(rest),
        ("cost", "add") => app.cost_add(rest),
        ("cost", "list") => app.cost_list(rest),
        ("cost", "remove") => app.cost_remove(rest),
        _ => Err(usage(format!(
            "unknown command: {}",
            format!("{cmd} {sub}").trim()
        ))),
    }
}

static INTERRUPTED: AtomicBool = AtomicBool::new(false);

extern "C" fn handle_signal(_: libc::c_int) {
    INTERRUPTED.store(true, Ordering::SeqCst);
}

fn install_signal_handlers() {
    unsafe {
        libc::signal(
            libc::SIGINT,
            handle_signal as *const () as libc::sighandler_t,
        );
        libc::signal(
            libc::SIGTERM,
            handle_signal as *const () as libc::sighandler_t,
        );
    }
}

fn main() {
    install_signal_handlers();
    let args: Vec<String> = env::args().skip(1).collect();
    match run(args) {
        Ok(()) => {}
        Err(AppError::Usage(message)) => {
            eprintln!("error: {message}\n\n{USAGE}");
            std::process::exit(2);
        }
        Err(AppError::Message(message)) => {
            eprintln!("error: {message}");
            std::process::exit(1);
        }
    }
}
