//! EasyNet controller CLI (Rust core). Mirrors the Go v0.1 CLI while the core
//! migrates; state format is shared with the Go implementation.

use std::env;
use std::fmt;
use std::fs;
use std::io::{self, Read, Write};
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use easynet_core::backup::{self, BackupError};
use easynet_core::cloud::{self, CloudError, CloudMeta, CreateRequest, Provider};
use easynet_core::costs::{self, CostError};
use easynet_core::deploy::{self, DeployError};
use easynet_core::dns::{self, DnsError};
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
  deploy NAME --env FILE [--profile compat|balanced|strict] [--source DIR] [--yes]
  status NAME
  logs NAME [SERVICE]              脱敏日志快照，默认 40 行，指定服务或 deploy 时 120 行
  traffic NAME                     查看服务端网卡累计流量
  restart NAME SERVICE|all
  upgrade NAME --tag TAG --sha256 SHA 校验摘要、升级并自动回滚失败

Client
  profile fetch NAME                fetch generated client configs
  profile hysteria2 NAME NEW_FILE   export private native client YAML offline
  connect NAME [--engine sing-box] [--port 7890] [--system-proxy]

Operations (v0.4)
  backup create NAME
  backup verify NAME
  backup export-key NAME NEW_FILE
  backup import-key NAME FILE
  backup list NAME
  backup restore NAME [ARCHIVE|latest] [--source DIR] [--dry-run] [--migrate-to PROFILE] [--yes]
  cost add --server NAME --amount N --currency USD [--date YYYY-MM-DD] [--note TEXT]
  cost list [--server NAME]
  cost remove ID

Cloud / BYOC (v0.6)
  cloud usage NAME
  cloud billing                     Vultr account snapshot (JSON)
  cloud firewall NAME
  cloud auth vultr --key-file FILE | --key-stdin
  cloud plans [--provider vultr] [--region ID] [--ipv4] [--min-memory MB] [--limit N]
  cloud regions [--provider vultr]
  cloud os [--provider vultr] [--family NAME]
  cloud instances [--provider vultr]
  cloud create NAME --plan PLAN --region REGION [--os-id ID|--os-name NAME]
      [--label LABEL] [--hostname HOST] [--ssh-key-file FILE]
      [--dns-host HOST] [--env FILE [--profile compat|balanced|strict]]
      [--source DIR] [--restore-backup SERVER[:ARCHIVE]] [--yes]
  cloud destroy NAME [--yes]

DNS automation (Cloudflare first)
  dns auth cloudflare --domain ZONE --token-file FILE|--token-stdin [--zone-id ID]
  dns status
  dns records HOST
  dns set HOST --ip IP [--yes]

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

impl From<CloudError> for AppError {
    fn from(error: CloudError) -> Self {
        Self::Message(error.to_string())
    }
}

impl From<DnsError> for AppError {
    fn from(error: DnsError) -> Self {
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
        let Some(env_path) = env_path else {
            return Err(usage(
                "deploy NAME --env FILE [--profile compat|balanced|strict] [--source DIR] [--yes]",
            ));
        };
        let env_file = deploy::read_env(&PathBuf::from(&env_path))?;
        let requested_profile = profile_name.clone();
        let profile_name = profile_name.unwrap_or_else(|| match env_file.get("EASYNET_PROFILE") {
            "" => deploy::DEFAULT_PROFILE.into(),
            value => value.into(),
        });
        if !deploy::valid_profile(&profile_name) {
            return Err(usage(
                "deploy NAME --env FILE [--profile compat|balanced|strict] [--source DIR] [--yes]",
            ));
        }
        let target = self.server(&name)?;
        let root = if let Some(source) = source {
            PathBuf::from(source)
        } else {
            deploy::find_source(&env::current_dir().map_err(|e| AppError::message(e.to_string()))?)?
        };
        if fs::metadata(root.join("server").join("deploy.sh")).is_err() {
            return Err(AppError::message(format!(
                "{} does not contain server/deploy.sh",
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
        let env_content = env_file.for_deploy(requested_profile.as_deref());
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
            state::write_secret(&path, &out)?;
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
        let mut system_proxy = false;
        let mut index = 1;
        while index < args.len() {
            match args[index].as_str() {
                "--engine" => engine_name = next_value(args, &mut index, "--engine")?,
                "--port" => {
                    port = next_value(args, &mut index, "--port")?
                        .parse()
                        .map_err(|_| usage("connect: invalid port"))?
                }
                "--system-proxy" => system_proxy = true,
                other => return Err(usage(format!("connect: unknown argument {other}"))),
            }
            index += 1;
        }
        if port == 0 {
            return Err(usage(
                "connect NAME [--engine sing-box] [--port 7890] [--system-proxy]",
            ));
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
        let source = state::read_secret(&profile.path(engine.input()))?;
        let config = engine.prepare(
            &source,
            Options {
                listen_port: port,
                mode: Mode::Proxy,
                ..Default::default()
            },
        )?;
        let run_path = profile.dir.join(format!("run-{}.json", engine.name()));
        state::write_private(&run_path, &config)?;
        engine.check(&run_path)?;
        let mut proxy_guard = if system_proxy {
            let guard = SystemProxyGuard::enable(port)?;
            println!(
                "system proxy enabled on {} -> 127.0.0.1:{port} (restored on exit)",
                guard.service
            );
            Some(guard)
        } else {
            None
        };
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
        let run_result = engine.run(&run_path, &mut stdout, &mut stderr, &cancel);
        if let Some(mut guard) = proxy_guard.take() {
            guard.restore();
            println!("system proxy restored on {}", guard.service);
        }
        run_result?;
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
        let mut backup_server = name.clone();
        let mut yes = false;
        let mut dry_run = false;
        let mut migrate_to = None;
        let mut index = 1;
        while index < args.len() {
            match args[index].as_str() {
                "--source" => source = Some(next_value(args, &mut index, "--source")?),
                "--backup-server" => {
                    backup_server = next_value(args, &mut index, "--backup-server")?
                }
                "--yes" => yes = true,
                "--dry-run" => dry_run = true,
                "--migrate-to" => migrate_to = Some(next_value(args, &mut index, "--migrate-to")?),
                other if other.starts_with('-') => {
                    return Err(usage(format!("backup restore: unknown argument {other}")));
                }
                other => {
                    if archive_arg.is_some() {
                        return Err(usage(
                            "backup restore NAME [ARCHIVE|latest] [--source DIR] [--dry-run] [--migrate-to PROFILE] [--yes]",
                        ));
                    }
                    archive_arg = Some(other.to_string());
                }
            }
            index += 1;
        }
        if !inventory::valid_id(&backup_server) {
            return Err(AppError::message(format!(
                "invalid backup server name: {backup_server}"
            )));
        }
        let backup_dir = self.dirs.root.join("backups").join(&backup_server);
        let archive_path = match archive_arg.as_deref() {
            None | Some("latest") => {
                let manifests = backup::backup_list(&self.dirs, &backup_server)?;
                let Some((_, latest)) = manifests.last() else {
                    return Err(AppError::message(format!(
                        "no backups for {backup_server}; run backup create {backup_server}"
                    )));
                };
                backup_dir.join(&latest.archive)
            }
            Some(value) => {
                if value.contains('/') || value.contains('\\') || value.starts_with('.') {
                    return Err(AppError::message(
                        "backup archive must be a file name under the backup directory",
                    ));
                }
                let path = backup_dir.join(value);
                if path.is_file() {
                    path
                } else {
                    return Err(AppError::message(format!(
                        "backup archive not found: {value}"
                    )));
                }
            }
        };
        let (manifest, summary) = backup::preview_restore(
            &self.dirs,
            &backup_server,
            &archive_path,
            migrate_to.as_deref(),
        )?;
        println!("restore preview: {summary}");
        if dry_run {
            return Ok(());
        }
        let target = self.server(&name)?;
        let root = if let Some(source) = source {
            PathBuf::from(source)
        } else {
            deploy::find_source(&env::current_dir().map_err(|e| AppError::message(e.to_string()))?)?
        };
        if fs::metadata(root.join("server").join("deploy.sh")).is_err() {
            return Err(AppError::message(format!(
                "{} does not contain server/deploy.sh",
                root.display()
            )));
        }
        println!(
            "restore plan for {name} ({}):
  backup: {}
  archive: {}
  sha256: {}
  source: {}
  this overwrites /opt/easynet/.env, /var/lib/easynet, /etc/ssl/easynet-edge and /root/.acme.sh on the server, then runs deploy",
            endpoint(&target).addr(),
            backup_server,
            archive_path.display(),
            manifest.sha256,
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
        if migrate_to.is_some() {
            // Snapshot an existing installation before any upload or extraction.
            let installed = client.output(&remote::as_root(sudo,
                "if [ -f /opt/easynet/.env ]; then echo installed; elif [ ! -e /var/lib/easynet ] && [ ! -e /opt/easynet ]; then echo empty; else exit 1; fi"))?;
            match installed.as_slice() {
                b"installed\n" => {
                    let snapshot =
                        backup::create(&client, &self.dirs, &name, &target.ssh.host, sudo)?;
                    let location = self
                        .dirs
                        .root
                        .join("backups")
                        .join(&name)
                        .join(&snapshot.archive);
                    backup::verify_backup_for(&self.dirs, &name, &location)?;
                    println!("rollback backup: {}", snapshot.archive);
                }
                b"empty\n" => (),
                _ => {
                    return Err(AppError::message(
                        "cannot verify target state before migration",
                    ));
                }
            }
        }
        let result = backup::restore_with_migration(
            &client,
            &self.dirs,
            &backup_server,
            &archive_path,
            &root,
            sudo,
            &mut stdout,
            &mut stderr,
            migrate_to.as_deref(),
            Some(&manifest.sha256),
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

    fn cloud_provider(&self, name: &str) -> Result<Box<dyn Provider>, AppError> {
        cloud::provider(&self.dirs, name).map_err(AppError::from)
    }

    fn cloud_auth(&self, args: &[String]) -> Result<(), AppError> {
        let provider = leading_name(args, "cloud auth")?;
        let mut key_file = None;
        let mut key_stdin = false;
        let mut index = 1;
        while index < args.len() {
            match args[index].as_str() {
                "--key-file" => key_file = Some(next_value(args, &mut index, "--key-file")?),
                "--key-stdin" => key_stdin = true,
                other => return Err(usage(format!("cloud auth: unknown argument {other}"))),
            }
            index += 1;
        }
        let key = match (key_file, key_stdin) {
            (Some(path), false) => fs::read_to_string(expand_path(&path))?,
            (None, true) => {
                let mut text = String::new();
                io::stdin().read_to_string(&mut text)?;
                text
            }
            _ => {
                return Err(usage("cloud auth PROVIDER --key-file FILE | --key-stdin"));
            }
        };
        let path = cloud::store_key(&self.dirs, &provider, &key)?;
        println!("saved {provider} API key to {} (mode 600)", path.display());
        Ok(())
    }

    fn cloud_plans(&self, args: &[String]) -> Result<(), AppError> {
        let mut provider_name = String::from("vultr");
        let mut region = None;
        let mut ipv4 = false;
        let mut min_memory: u64 = 0;
        let mut limit: usize = 50;
        let mut index = 0;
        while index < args.len() {
            match args[index].as_str() {
                "--provider" => provider_name = next_value(args, &mut index, "--provider")?,
                "--region" => region = Some(next_value(args, &mut index, "--region")?),
                "--ipv4" => ipv4 = true,
                "--min-memory" => {
                    min_memory = next_value(args, &mut index, "--min-memory")?
                        .parse()
                        .map_err(|_| usage("cloud plans: invalid --min-memory"))?;
                }
                "--limit" => {
                    limit = next_value(args, &mut index, "--limit")?
                        .parse()
                        .map_err(|_| usage("cloud plans: invalid --limit"))?;
                }
                other => return Err(usage(format!("cloud plans: unknown argument {other}"))),
            }
            index += 1;
        }
        let provider = self.cloud_provider(&provider_name)?;
        let mut plans = provider.plans()?;
        plans.retain(|plan| {
            (!ipv4 || plan.supports_ipv4)
                && plan.ram_mb >= min_memory
                && region
                    .as_ref()
                    .is_none_or(|want| plan.locations.iter().any(|location| location == want))
        });
        plans.sort_by(|a, b| {
            a.monthly_usd
                .partial_cmp(&b.monthly_usd)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| a.id.cmp(&b.id))
        });
        println!("ID\tTYPE\tVCPU\tRAM_MB\tDISK_GB\tUSD_MONTH\tUSD_HOUR\tIPV4\tLOCATIONS");
        for plan in plans.iter().take(limit) {
            println!(
                "{}\t{}\t{}\t{}\t{}\t{:.2}\t{:.3}\t{}\t{}",
                plan.id,
                plan.kind,
                plan.vcpu_count,
                plan.ram_mb,
                plan.disk_gb,
                plan.monthly_usd,
                plan.hourly_usd,
                if plan.supports_ipv4 { "yes" } else { "no" },
                plan.locations.join(",")
            );
        }
        Ok(())
    }

    fn cloud_regions(&self, args: &[String]) -> Result<(), AppError> {
        let mut provider_name = String::from("vultr");
        let mut index = 0;
        while index < args.len() {
            match args[index].as_str() {
                "--provider" => provider_name = next_value(args, &mut index, "--provider")?,
                other => return Err(usage(format!("cloud regions: unknown argument {other}"))),
            }
            index += 1;
        }
        let provider = self.cloud_provider(&provider_name)?;
        let mut regions = provider.regions()?;
        regions.sort_by(|a, b| a.id.cmp(&b.id));
        println!("ID\tCITY\tCOUNTRY\tCONTINENT");
        for region in regions {
            println!(
                "{}\t{}\t{}\t{}",
                region.id, region.city, region.country, region.continent
            );
        }
        Ok(())
    }

    fn cloud_os(&self, args: &[String]) -> Result<(), AppError> {
        let mut provider_name = String::from("vultr");
        let mut family = None;
        let mut index = 0;
        while index < args.len() {
            match args[index].as_str() {
                "--provider" => provider_name = next_value(args, &mut index, "--provider")?,
                "--family" => family = Some(next_value(args, &mut index, "--family")?),
                other => return Err(usage(format!("cloud os: unknown argument {other}"))),
            }
            index += 1;
        }
        let provider = self.cloud_provider(&provider_name)?;
        let mut images = provider.os_images()?;
        images.retain(|image| {
            family.as_ref().is_none_or(|want| {
                image.family.eq_ignore_ascii_case(want)
                    || image
                        .name
                        .to_ascii_lowercase()
                        .contains(&want.to_ascii_lowercase())
            })
        });
        images.sort_by(|a, b| a.name.cmp(&b.name).then_with(|| a.id.cmp(&b.id)));
        println!("ID\tNAME\tFAMILY\tARCH");
        for image in images {
            println!(
                "{}\t{}\t{}\t{}",
                image.id, image.name, image.family, image.arch
            );
        }
        Ok(())
    }

    fn cloud_instances(&self, args: &[String]) -> Result<(), AppError> {
        let mut provider_name = String::from("vultr");
        let mut index = 0;
        while index < args.len() {
            match args[index].as_str() {
                "--provider" => provider_name = next_value(args, &mut index, "--provider")?,
                other => return Err(usage(format!("cloud instances: unknown argument {other}"))),
            }
            index += 1;
        }
        let provider = self.cloud_provider(&provider_name)?;
        let mut instances = provider.instances()?;
        instances.sort_by(|a, b| a.label.cmp(&b.label).then_with(|| a.id.cmp(&b.id)));
        println!("ID\tLABEL\tREGION\tPLAN\tSTATUS\tPOWER\tIP\tOS");
        for instance in instances {
            println!(
                "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
                instance.id,
                instance.label,
                instance.region,
                instance.plan,
                instance.status,
                instance.power_status,
                instance.main_ip,
                instance.os
            );
        }
        Ok(())
    }

    fn cloud_create(&self, args: &[String]) -> Result<(), AppError> {
        let name = leading_name(args, "cloud create")?;
        let mut provider_name = String::from("vultr");
        let mut plan_id = None;
        let mut region_id = None;
        let mut os_id = None;
        let mut os_name = None;
        let mut label = name.clone();
        let mut hostname = None;
        let mut ssh_key_file = None;
        let mut ssh_key_name = format!(
            "easynet-{}",
            env::var("USER").unwrap_or_else(|_| "local".to_string())
        );
        let mut env_path = None;
        let mut profile_name = None;
        let mut source = None;
        let mut restore_backup = None;
        let mut dns_host = None;

        let mut yes = false;
        let mut wait_seconds: u64 = 600;
        let mut index = 1;
        while index < args.len() {
            match args[index].as_str() {
                "--provider" => provider_name = next_value(args, &mut index, "--provider")?,
                "--plan" => plan_id = Some(next_value(args, &mut index, "--plan")?),
                "--region" => region_id = Some(next_value(args, &mut index, "--region")?),
                "--os-id" => {
                    let value = next_value(args, &mut index, "--os-id")?;
                    os_id = Some(
                        value
                            .parse::<u32>()
                            .map_err(|_| usage("cloud create: invalid --os-id"))?,
                    );
                }
                "--os-name" => os_name = Some(next_value(args, &mut index, "--os-name")?),
                "--label" => label = next_value(args, &mut index, "--label")?,
                "--hostname" => hostname = Some(next_value(args, &mut index, "--hostname")?),
                "--ssh-key-file" => {
                    ssh_key_file = Some(next_value(args, &mut index, "--ssh-key-file")?)
                }
                "--ssh-key-name" => ssh_key_name = next_value(args, &mut index, "--ssh-key-name")?,
                "--env" => env_path = Some(next_value(args, &mut index, "--env")?),
                "--profile" => profile_name = Some(next_value(args, &mut index, "--profile")?),
                "--source" => source = Some(next_value(args, &mut index, "--source")?),
                "--restore-backup" => {
                    restore_backup = Some(next_value(args, &mut index, "--restore-backup")?)
                }
                "--dns-host" => dns_host = Some(next_value(args, &mut index, "--dns-host")?),
                "--record-cost" => {
                    eprintln!("--record-cost is deprecated; no list price will be recorded")
                }
                "--yes" => yes = true,
                "--wait-seconds" => {
                    wait_seconds = next_value(args, &mut index, "--wait-seconds")?
                        .parse()
                        .map_err(|_| usage("cloud create: invalid --wait-seconds"))?;
                }
                other => return Err(usage(format!("cloud create: unknown argument {other}"))),
            }
            index += 1;
        }
        let (Some(plan_id), Some(region_id)) = (plan_id, region_id) else {
            return Err(usage(
                "cloud create NAME --plan PLAN --region REGION [--os-id ID|--os-name NAME] ...",
            ));
        };
        if os_id.is_none() && os_name.is_none() {
            return Err(usage("cloud create: specify --os-id ID or --os-name NAME"));
        }
        if env_path.is_some() != profile_name.is_some() {
            return Err(usage(
                "cloud create: --env and --profile must be used together",
            ));
        }
        if let Some(profile) = profile_name.as_deref()
            && !deploy::valid_profile(profile)
        {
            return Err(usage(
                "cloud create: profile must be compat, balanced or strict",
            ));
        }
        if restore_backup.is_some() && env_path.is_some() {
            return Err(usage(
                "cloud create: --restore-backup and --env/--profile are mutually exclusive",
            ));
        }
        if self
            .snapshot()?
            .targets
            .iter()
            .any(|target| target.id == name)
        {
            return Err(AppError::message(format!(
                "server {name} is already in the inventory; choose another NAME"
            )));
        }
        if cloud::load_meta(&self.dirs, &name)?.is_some() {
            return Err(AppError::message(format!(
                "cloud metadata for {name} already exists; choose another NAME"
            )));
        }

        let provider = self.cloud_provider(&provider_name)?;
        let plans = provider.plans()?;
        let plan = plans
            .iter()
            .find(|plan| plan.id == plan_id)
            .cloned()
            .ok_or_else(|| AppError::message(format!("unknown plan {plan_id:?}")))?;
        if !plan.supports_ipv4 {
            return Err(AppError::message(format!(
                "plan {} is IPv6-only; EasyNet BYOC requires an IPv4 plan",
                plan.id
            )));
        }
        let regions = provider.regions()?;
        if !regions.iter().any(|region| region.id == region_id) {
            return Err(AppError::message(format!("unknown region {region_id:?}")));
        }
        if !plan.locations.iter().any(|location| location == &region_id) {
            return Err(AppError::message(format!(
                "plan {} is not available in {} (available: {})",
                plan.id,
                region_id,
                plan.locations.join(", ")
            )));
        }
        let images = provider.os_images()?;
        let image = if let Some(id) = os_id {
            images
                .iter()
                .find(|image| image.id == id)
                .cloned()
                .ok_or_else(|| AppError::message(format!("unknown OS id {id}")))?
        } else {
            let wanted = os_name.as_deref().unwrap_or_default();
            images
                .iter()
                .find(|image| image.name.eq_ignore_ascii_case(wanted))
                .cloned()
                .ok_or_else(|| AppError::message(format!("unknown OS name {wanted:?}")))?
        };
        let label_for_check = label.clone();
        if let Some(existing) = provider
            .instances()?
            .into_iter()
            .find(|instance| instance.label.eq_ignore_ascii_case(&label_for_check))
        {
            return Err(AppError::message(format!(
                "an instance with label {:?} already exists (id {}); refusing to create or modify it",
                label, existing.id
            )));
        }
        let hostname = hostname.unwrap_or_else(|| {
            let lower: String = label
                .to_ascii_lowercase()
                .chars()
                .map(|c| {
                    if c.is_ascii_alphanumeric() || c == '-' {
                        c
                    } else {
                        '-'
                    }
                })
                .collect();
            lower.trim_matches('-').to_string()
        });
        if hostname.is_empty() || hostname.len() > 63 {
            return Err(AppError::message("invalid hostname (use 1-63 characters)"));
        }
        let ssh_key_file = ssh_key_file.unwrap_or_else(|| {
            let home = env::var("HOME").unwrap_or_else(|_| ".".to_string());
            format!("{home}/.ssh/id_ed25519.pub")
        });
        let public_key = cloud::local_public_key(&expand_path(&ssh_key_file))?;

        println!(
            "Provision plan for {name} on {}:
  plan        {} ({} vCPU, {} MB RAM, {} GB disk)
  price       ${:.2}/month (${:.3}/hour)
  region      {}
  os          {} (id {})
  label       {}
  backups     disabled
  hostname    {}
  note        billable from creation; confirm before continuing",
            provider.name(),
            plan.id,
            plan.vcpu_count,
            plan.ram_mb,
            plan.disk_gb,
            plan.monthly_usd,
            plan.hourly_usd,
            region_id,
            image.name,
            image.id,
            label,
            hostname
        );
        if !yes && !confirm("Create this billable instance?") {
            return Err(AppError::message("cancelled; nothing was created"));
        }
        let key_id = provider.ensure_ssh_key(&ssh_key_name, &public_key)?;
        println!("ssh key ready (id {key_id})");
        let created = provider.create_instance(&CreateRequest {
            label: label.clone(),
            hostname: hostname.clone(),
            region: region_id.clone(),
            plan: plan.id.clone(),
            os_id: image.id,
            ssh_key_ids: vec![key_id],
            backups: false,
        })?;
        let mut meta = CloudMeta {
            version: 1,
            provider: provider.name().to_string(),
            server: name.clone(),
            instance_id: created.id.clone(),
            label: label.clone(),
            host: created.main_ip.clone(),
            region: region_id.clone(),
            plan: plan.id.clone(),
            os_id: image.id,
            monthly_usd: plan.monthly_usd,
            hourly_usd: plan.hourly_usd,
            created_unix: cloud::now_unix(),
            account_id: None,
        };
        cloud::save_meta(&self.dirs, &meta)?;
        println!("instance created: id={} label={label}", created.id);
        let deadline = Instant::now() + Duration::from_secs(wait_seconds);
        let active = loop {
            let current = provider.get_instance(&created.id)?;
            match current {
                Some(instance)
                    if instance.status == "active"
                        && !instance.main_ip.is_empty()
                        && instance.main_ip != "0.0.0.0" =>
                {
                    break instance;
                }
                Some(instance) => {
                    if Instant::now() >= deadline {
                        return Err(AppError::message(format!(
                            "timed out waiting for instance {} to become active (last status={}, ip={}); metadata saved for cloud destroy",
                            created.id, instance.status, instance.main_ip
                        )));
                    }
                }
                None => {
                    return Err(AppError::message(format!(
                        "instance {} disappeared from provider after creation",
                        created.id
                    )));
                }
            }
            thread::sleep(Duration::from_secs(5));
        };
        meta.host = active.main_ip.clone();
        cloud::save_meta(&self.dirs, &meta)?;
        println!(
            "instance ready: root@{} (status={}, ip={})",
            active.main_ip, active.status, active.main_ip
        );

        let target = Target {
            id: name.clone(),
            kind: "ExistingServer".into(),
            ssh: Ssh {
                host: active.main_ip.clone(),
                port: 22,
                user: "root".into(),
            },
            credential_ref: "cred_agent".into(),
            privilege: Privilege {
                mode: "effective-root".into(),
                sudo_policy: String::new(),
            },
        };
        target
            .validate()
            .map_err(|_| AppError::message("provider returned an invalid instance IP"))?;
        let snapshot = self.snapshot()?;
        if snapshot.targets.iter().any(|item| item.id == name) {
            return Err(AppError::message(format!(
                "server {name} appeared in inventory concurrently"
            )));
        }
        inventory::mutate(
            &self.dirs.inventory(),
            "add",
            &name,
            target,
            snapshot.generation,
        )?;
        println!("added {name} to inventory ({})", active.main_ip);
        loop {
            match self.server_trust(&[name.clone(), "--yes".into()]) {
                Ok(()) => break,
                Err(error) => {
                    let message = error.to_string();
                    if Instant::now() >= deadline {
                        return Err(AppError::message(format!(
                            "instance {} created and added to inventory, but SSH trust failed: {message}",
                            active.id
                        )));
                    }
                    thread::sleep(Duration::from_secs(5));
                }
            }
        }
        if let Some(host) = dns_host {
            let applied = dns::set_a(&self.dirs, &host, &active.main_ip, true)?;
            println!(
                "DNS {} {} -> {} (DNS-only; removed AAAA: {})",
                applied.host, applied.ip, applied.action, applied.removed_aaaa
            );
        }
        if let Some(restore_spec) = restore_backup {
            let (backup_server, archive_arg) = match restore_spec.split_once(':') {
                Some((server, archive)) => (server.to_string(), archive.to_string()),
                None => (restore_spec.clone(), "latest".to_string()),
            };
            let mut restore_args = vec![
                name.clone(),
                archive_arg,
                "--backup-server".into(),
                backup_server,
                "--yes".into(),
            ];
            if let Some(source) = source.clone() {
                restore_args.push("--source".into());
                restore_args.push(source);
            }
            self.backup_restore(&restore_args)?;
        } else if let (Some(env_path), Some(profile_name)) = (env_path, profile_name) {
            let mut deploy_args = vec![
                name.clone(),
                "--env".into(),
                env_path,
                "--profile".into(),
                profile_name,
                "--yes".into(),
            ];
            if let Some(source) = source {
                deploy_args.push("--source".into());
                deploy_args.push(source);
            }
            self.deploy(&deploy_args)?;
        } else {
            println!(
                "next: easynet-controller server check {name}\n      easynet-controller deploy {name} --env FILE --profile compat --yes\n      easynet-controller backup restore {name} latest --backup-server SOURCE --yes"
            );
        }
        Ok(())
    }

    fn cloud_inspect(&self, op: &str, args: &[String]) -> Result<(), AppError> {
        let name = leading_name(args, op)?;
        let meta = cloud::load_meta(&self.dirs, &name)?
            .ok_or_else(|| AppError::message("managed instance required"))?;
        if meta.account_id.is_some() {
            return Err(AppError::message(
                "use the associated app account for this instance",
            ));
        }
        let provider = self.cloud_provider(&meta.provider)?;
        let id = &meta.instance_id;
        let instance = provider
            .get_instance(id)?
            .ok_or_else(|| AppError::message("instance no longer exists"))?;
        if instance.id != *id
            || instance.label != meta.label
            || instance.main_ip != meta.host
            || meta.server != name
        {
            return Err(AppError::message("instance identity mismatch"));
        }
        match (op, &args[1..]) {
            ("firewall", []) => {
                let group = provider.firewall(id)?;
                println!("{name} ({id}) firewall: {group:?}");
            }
            ("usage", []) => {
                let days = provider.traffic(id)?;
                println!("DATE  IN_BYTES  OUT_BYTES");
                for row in &days {
                    println!(
                        "{}  {}  {}",
                        row.date, row.incoming_bytes, row.outgoing_bytes
                    );
                }
                if days.is_empty() {
                    println!("No daily traffic data reported by the provider.");
                }
            }
            _ => {
                return Err(usage("cloud usage NAME | cloud firewall NAME"));
            }
        }
        Ok(())
    }

    fn cloud_destroy(&self, args: &[String]) -> Result<(), AppError> {
        let name = leading_name(args, "cloud destroy")?;
        let mut yes = false;
        let mut index = 1;
        while index < args.len() {
            match args[index].as_str() {
                "--yes" => yes = true,
                other => return Err(usage(format!("cloud destroy: unknown argument {other}"))),
            }
            index += 1;
        }
        let Some(meta) = cloud::load_meta(&self.dirs, &name)? else {
            return Err(AppError::message(format!(
                "refusing to destroy {name}: no EasyNet cloud metadata exists for it (pre-existing/production instances are never deleted)"
            )));
        };
        let provider = self.cloud_provider(&meta.provider)?;
        let Some(instance) = provider.get_instance(&meta.instance_id)? else {
            println!(
                "instance {} ({}) already absent; removing local cloud metadata",
                meta.instance_id, meta.label
            );
            cloud::remove_meta(&self.dirs, &name)?;
            return Ok(());
        };
        if instance.id != meta.instance_id || instance.label != meta.label {
            return Err(AppError::message(format!(
                "provider instance mismatch for {name}: metadata id={} label={}, provider id={} label={}; refusing",
                meta.instance_id, meta.label, instance.id, instance.label
            )));
        }
        match backup::latest_verified(&self.dirs, &name) {
            Ok(m) if m.host == meta.host && m.version == 2 => println!(
                "Verified local encrypted backup: {} (check its age and offline key before deletion)",
                m.archive
            ),
            _ => eprintln!(
                "WARNING: no verified encrypted local backup matching this host; deletion may lose all server data."
            ),
        }
        println!(
            "Destroy plan for {name}:
  provider    {}
  instance    {} (label {})
  region      {}
  plan        {} (${:.2}/month list)
  ip          {}
  inventory   left in place; remove with: easynet-controller server remove {name}",
            meta.provider,
            meta.instance_id,
            meta.label,
            meta.region,
            meta.plan,
            meta.monthly_usd,
            instance.main_ip
        );
        if !yes && !confirm("Destroy this billable instance?") {
            return Err(AppError::message("cancelled; nothing was destroyed"));
        }
        provider.delete_instance(&meta.instance_id)?;
        cloud::remove_meta(&self.dirs, &name)?;
        println!(
            "destroy requested for {} ({})",
            meta.instance_id, meta.label
        );
        Ok(())
    }

    fn dns_auth(&self, args: &[String]) -> Result<(), AppError> {
        let provider = leading_name(args, "dns auth")?;
        if provider != "cloudflare" {
            return Err(AppError::message(format!(
                "unknown DNS provider {provider:?} (available: cloudflare)"
            )));
        }
        let mut domain = None;
        let mut zone_id = None;
        let mut token_file = None;
        let mut token_stdin = false;
        let mut index = 1;
        while index < args.len() {
            match args[index].as_str() {
                "--domain" => domain = Some(next_value(args, &mut index, "--domain")?),
                "--zone-id" => zone_id = Some(next_value(args, &mut index, "--zone-id")?),
                "--token-file" => token_file = Some(next_value(args, &mut index, "--token-file")?),
                "--token-stdin" => token_stdin = true,
                other => return Err(usage(format!("dns auth: unknown argument {other}"))),
            }
            index += 1;
        }
        let Some(domain) = domain else {
            return Err(usage(
                "dns auth cloudflare --domain ZONE --token-file FILE|--token-stdin [--zone-id ID]",
            ));
        };
        let token = match (token_file, token_stdin) {
            (Some(path), false) => fs::read_to_string(expand_path(&path))?,
            (None, true) => {
                let mut text = String::new();
                io::stdin().read_to_string(&mut text)?;
                text
            }
            _ => {
                return Err(usage(
                    "dns auth: specify --token-file FILE or --token-stdin",
                ));
            }
        };
        let status = dns::auth_cloudflare(&self.dirs, &domain, &token, zone_id.as_deref())?;
        println!(
            "saved Cloudflare DNS config (mode 600): provider={} zones={}",
            status.provider,
            status
                .zones
                .iter()
                .map(|zone| format!("{}={}", zone.domain, zone.zone_id))
                .collect::<Vec<_>>()
                .join(", ")
        );
        Ok(())
    }

    fn dns_status(&self, args: &[String]) -> Result<(), AppError> {
        if !args.is_empty() {
            return Err(usage("dns status takes no arguments"));
        }
        let status = dns::status(&self.dirs)?;
        if !status.configured {
            println!("DNS automation not configured (run: dns auth cloudflare ...)");
            return Ok(());
        }
        println!("provider\t{}", status.provider);
        for zone in status.zones {
            println!("zone\t{}\t{}", zone.domain, zone.zone_id);
        }
        Ok(())
    }

    fn dns_records(&self, args: &[String]) -> Result<(), AppError> {
        if args.len() != 1 {
            return Err(usage("dns records HOST"));
        }
        let records = dns::records(&self.dirs, &args[0])?;
        println!("ID\tTYPE\tNAME\tCONTENT\tPROXIED\tTTL");
        for record in records {
            println!(
                "{}\t{}\t{}\t{}\t{}\t{}",
                record.id,
                record.rtype,
                record.name,
                record.content,
                if record.proxied { "yes" } else { "no" },
                record.ttl
            );
        }
        Ok(())
    }

    fn dns_set(&self, args: &[String]) -> Result<(), AppError> {
        let Some(host) = args
            .first()
            .filter(|value| !value.starts_with('-'))
            .cloned()
        else {
            return Err(usage("dns set HOST --ip IP [--yes]"));
        };
        let mut ip = None;
        let mut yes = false;
        let mut index = 1;
        while index < args.len() {
            match args[index].as_str() {
                "--ip" => ip = Some(next_value(args, &mut index, "--ip")?),
                "--yes" => yes = true,
                other => return Err(usage(format!("dns set: unknown argument {other}"))),
            }
            index += 1;
        }
        let Some(ip) = ip else {
            return Err(usage("dns set HOST --ip IP [--yes]"));
        };
        if !yes
            && !confirm(&format!(
                "Set DNS A {host} -> {ip} (DNS-only, remove AAAA for this exact host)?"
            ))
        {
            return Err(AppError::message("cancelled; DNS was not changed"));
        }
        let applied = dns::set_a(&self.dirs, &host, &ip, true)?;
        println!(
            "DNS {} {} -> {} (DNS-only; removed AAAA: {})",
            applied.host, applied.ip, applied.action, applied.removed_aaaa
        );
        Ok(())
    }

    fn upgrade(&self, args: &[String]) -> Result<(), AppError> {
        let name = leading_name(args, "upgrade")?;
        let mut tag = None;
        let mut sha = None;
        let mut index = 1;
        while index < args.len() {
            match args[index].as_str() {
                "--tag" => tag = Some(next_value(args, &mut index, "--tag")?),
                "--sha256" => sha = Some(next_value(args, &mut index, "--sha256")?),
                other => return Err(usage(format!("upgrade: unknown argument {other}"))),
            }
            index += 1;
        }
        let (Some(tag), Some(sha)) = (tag, sha) else {
            return Err(usage("upgrade NAME --tag TAG --sha256 SHA"));
        };
        let command =
            easynet_core::operations::upgrade_command(&tag, &sha).map_err(AppError::message)?;
        let target = self.server(&name)?;
        let client = self.dial(&target)?;
        let sudo = target.privilege.mode == "sudo";
        let mut stdout = Vec::new();
        let mut stderr = Vec::new();
        let code = client.run(
            &remote::as_root(sudo, &command),
            None,
            &mut stdout,
            &mut stderr,
        )?;
        let _ = client.close();
        let mut text = String::from_utf8_lossy(&stdout).to_string();
        let err = String::from_utf8_lossy(&stderr);
        if !err.is_empty() {
            if !text.is_empty() && !text.ends_with('\n') {
                text.push('\n');
            }
            text.push_str(&err);
        }
        let text = easynet_core::operations::redact_logs(&text);
        print!("{text}");
        if code != 0 {
            return Err(AppError::message(format!("upgrade exited with {code}")));
        }
        Ok(())
    }

    fn ops(&self, cmd: &str, args: &[String]) -> Result<(), AppError> {
        let name = leading_name(args, cmd)?;
        let extra = &args[1..];
        match cmd {
            "status" if extra.is_empty() => {}
            "logs" if extra.len() <= 1 => {}
            "traffic" if extra.is_empty() => {}
            "restart" if extra.len() == 1 => {}
            _ => {
                return Err(usage(
                    "status NAME | logs NAME [SERVICE] | traffic NAME | restart NAME SERVICE|all",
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
        let snippet = if cmd == "logs" {
            easynet_core::operations::log_snapshot(extra.first().map(String::as_str))
                .map_err(AppError::message)?
        } else {
            let mut command_args = vec![cmd];
            command_args.extend(extra.iter().map(String::as_str));
            deploy::easynet_cmd(&command_args)
        };
        let target = self.server(&name)?;
        let client = self.dial(&target)?;
        let sudo = target.privilege.mode == "sudo";
        let command = remote::as_root(sudo, &snippet);
        let mut stdout = Vec::new();
        let mut stderr = Vec::new();
        let code = client.run(&command, None, &mut stdout, &mut stderr)?;
        for (bytes, is_err) in [(&stdout, false), (&stderr, true)] {
            if bytes.is_empty() {
                continue;
            }
            let text = String::from_utf8_lossy(bytes);
            let text = easynet_core::operations::redact_logs(&text);
            if is_err {
                eprint!("{text}")
            } else {
                print!("{text}")
            }
        }
        let _ = client.close();
        if code != 0 {
            return Err(AppError::message(format!(
                "easynet {cmd} exited with {code}"
            )));
        }
        Ok(())
    }
}

fn expand_path(path: &str) -> PathBuf {
    if let Some(rest) = path.strip_prefix("~/")
        && let Ok(home) = env::var("HOME")
    {
        return PathBuf::from(home).join(rest);
    }
    PathBuf::from(path)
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
    let (sub, rest) = if matches!(
        cmd.as_str(),
        "server" | "profile" | "backup" | "cost" | "cloud" | "dns"
    ) && !rest.is_empty()
    {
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
        ("traffic", "") => app.ops("traffic", rest),
        ("restart", "") => app.ops("restart", rest),
        ("upgrade", "") => app.upgrade(rest),
        ("profile", "hysteria2") => {
            use std::os::unix::fs::OpenOptionsExt;
            let [name, path] = rest else {
                return Err(usage("profile hysteria2 NAME NEW_FILE"));
            };
            if !inventory::valid_id(name) {
                return Err(usage("invalid server name"));
            }
            let input = state::read_secret(&app.dirs.profile(name).join("singbox"))?;
            let yaml =
                easynet_core::operations::hysteria_yaml(&input).map_err(AppError::message)?;
            fs::OpenOptions::new()
                .create_new(true)
                .write(true)
                .mode(0o600)
                .open(path)
                .and_then(|mut f| f.write_all(yaml.as_bytes()))
                .map_err(|e| AppError::message(e.to_string()))?;
            Ok(())
        }
        ("profile", "fetch") => app.profile_fetch(rest),
        ("connect", "") => app.connect(rest),
        ("backup", op @ ("export-key" | "import-key")) => {
            let [name, file] = rest else {
                return Err(usage("backup export-key|import-key NAME FILE"));
            };
            if op == "export-key" {
                backup::export_key(&app.dirs, name, std::path::Path::new(file))?;
            } else {
                backup::import_key(&app.dirs, name, std::path::Path::new(file))?;
            }
            Ok(())
        }
        ("backup", "verify") => {
            let [name] = rest else {
                return Err(usage("backup verify NAME"));
            };
            let m = backup::latest_verified(&app.dirs, name)?;
            println!("verified {} (v{}, host {})", m.archive, m.version, m.host);
            Ok(())
        }
        ("backup", "create") => app.backup_create(rest),
        ("backup", "list") => app.backup_list(rest),
        ("backup", "restore") => app.backup_restore(rest),
        ("cost", "add") => app.cost_add(rest),
        ("cost", "list") => app.cost_list(rest),
        ("cost", "remove") => app.cost_remove(rest),
        ("cloud", "auth") => app.cloud_auth(rest),
        ("cloud", "plans") => app.cloud_plans(rest),
        ("cloud", "regions") => app.cloud_regions(rest),
        ("cloud", "os") => app.cloud_os(rest),
        ("cloud", "instances") => app.cloud_instances(rest),
        ("cloud", "create") => app.cloud_create(rest),
        ("cloud", "billing") if rest.is_empty() => {
            let snapshot = app.cloud_provider("vultr")?.billing()?;
            println!(
                "{}",
                serde_json::to_string_pretty(&snapshot)
                    .map_err(|e| AppError::message(e.to_string()))?
            );
            Ok(())
        }
        ("cloud", op @ ("usage" | "firewall")) => app.cloud_inspect(op, rest),
        ("cloud", "destroy") => app.cloud_destroy(rest),
        ("dns", "auth") => app.dns_auth(rest),
        ("dns", "status") => app.dns_status(rest),
        ("dns", "records") => app.dns_records(rest),
        ("dns", "set") => app.dns_set(rest),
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

const NETWORKSETUP: &str = "/usr/sbin/networksetup";

#[derive(Debug, Clone, PartialEq, Eq, Default)]
struct ProxyState {
    enabled: bool,
    server: String,
    port: u16,
}

fn parse_default_interface(output: &str) -> Option<String> {
    output.lines().find_map(|line| {
        let rest = line.trim().strip_prefix("interface:")?;
        let name = rest.trim();
        (!name.is_empty()).then(|| name.to_string())
    })
}

fn parse_networkserviceorder(output: &str) -> Vec<(String, String)> {
    let mut services = Vec::new();
    let mut current: Option<String> = None;
    for line in output.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.split_once(") ").map(|(_, rest)| rest)
            && trimmed.starts_with('(')
            && !trimmed.contains("Hardware Port:")
        {
            let name = rest.trim();
            if trimmed.starts_with("(*") || name.is_empty() || name.starts_with('*') {
                current = None;
            } else {
                current = Some(name.to_string());
            }
            continue;
        }
        if let Some(service) = current.as_deref()
            && trimmed.contains("Hardware Port:")
            && let Some(device) = trimmed
                .split(',')
                .find_map(|part| part.trim().strip_prefix("Device:"))
                .map(|device| device.trim().trim_end_matches(')').trim())
                .filter(|device| !device.is_empty())
        {
            services.push((device.to_string(), service.to_string()));
            current = None;
        }
    }
    services
}

fn parse_nwi_interfaces(output: &str) -> Vec<String> {
    let mut interfaces = Vec::new();
    for line in output.lines() {
        let trimmed = line.trim();
        let Some(name) = trimmed.split_whitespace().next() else {
            continue;
        };
        if !trimmed.contains(": flags")
            || !trimmed.contains("(IPv4")
            || name.starts_with("utun")
            || name.starts_with("lo")
            || name.starts_with("bridge")
        {
            continue;
        }
        if !interfaces.iter().any(|item: &String| item == name) {
            interfaces.push(name.to_string());
        }
    }
    interfaces
}

fn parse_proxy_state(output: &str) -> ProxyState {
    let mut state = ProxyState::default();
    for line in output.lines() {
        let Some((key, value)) = line.split_once(':') else {
            continue;
        };
        let value = value.trim();
        match key.trim() {
            "Enabled" => state.enabled = value.eq_ignore_ascii_case("yes"),
            "Server" => state.server = value.to_string(),
            "Port" => state.port = value.parse().unwrap_or(0),
            _ => {}
        }
    }
    state
}

fn run_networksetup(args: &[&str]) -> Result<String, AppError> {
    let output = Command::new(NETWORKSETUP)
        .args(args)
        .output()
        .map_err(|error| AppError::message(format!("failed to run networksetup: {error}")))?;
    if !output.status.success() {
        let detail = String::from_utf8_lossy(&output.stderr).trim().to_string();
        let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
        let message = if detail.is_empty() { stdout } else { detail };
        return Err(AppError::message(format!(
            "networksetup {} failed: {}",
            args.join(" "),
            if message.is_empty() {
                "unknown error"
            } else {
                &message
            }
        )));
    }
    Ok(String::from_utf8_lossy(&output.stdout).to_string())
}

struct SystemProxyGuard {
    service: String,
    previous: Vec<(&'static str, ProxyState)>,
    active: bool,
}

impl SystemProxyGuard {
    fn enable(port: u16) -> Result<Self, AppError> {
        if !cfg!(target_os = "macos") {
            return Err(usage(
                "connect --system-proxy is supported on macOS only; local proxy mode still works with --port",
            ));
        }
        let route = Command::new("/sbin/route")
            .args(["-n", "get", "default"])
            .output()
            .map_err(|error| {
                AppError::message(format!("failed to inspect default route: {error}"))
            })?;
        let interface = parse_default_interface(&String::from_utf8_lossy(&route.stdout));
        let order = run_networksetup(&["-listnetworkserviceorder"])?;
        let services = parse_networkserviceorder(&order);
        let mut selected_service = interface.as_deref().and_then(|device| {
            services
                .iter()
                .find(|(dev, _)| dev == device)
                .map(|(_, name)| name.clone())
        });
        if selected_service.is_none() {
            let nwi = Command::new("/usr/sbin/scutil")
                .arg("--nwi")
                .output()
                .ok()
                .map(|output| String::from_utf8_lossy(&output.stdout).to_string())
                .unwrap_or_default();
            for device in parse_nwi_interfaces(&nwi) {
                if let Some((_, name)) = services.iter().find(|(dev, _)| *dev == device) {
                    selected_service = Some(name.clone());
                    break;
                }
            }
        }
        let service = selected_service
            .or_else(|| services.first().map(|(_, name)| name.clone()))
            .ok_or_else(|| {
                AppError::message("cannot find an active macOS network service for system proxy")
            })?;
        let kinds: [(&'static str, &'static str, &'static str, &'static str); 3] = [
            ("-getwebproxy", "-setwebproxy", "-setwebproxystate", "web"),
            (
                "-getsecurewebproxy",
                "-setsecurewebproxy",
                "-setsecurewebproxystate",
                "https",
            ),
            (
                "-getsocksfirewallproxy",
                "-setsocksfirewallproxy",
                "-setsocksfirewallproxystate",
                "socks",
            ),
        ];
        let mut previous = Vec::new();
        for (get_flag, _, _, label) in kinds {
            let output = run_networksetup(&[get_flag, &service])?;
            previous.push((label, parse_proxy_state(&output)));
        }
        let mut guard = Self {
            service: service.clone(),
            previous,
            active: false,
        };
        let port_text = port.to_string();
        for (_, set_flag, _, _) in kinds {
            if let Err(error) =
                run_networksetup(&[set_flag, &service, "127.0.0.1", port_text.as_str()])
            {
                guard.restore();
                return Err(AppError::message(format!(
                    "{error}；如提示权限不足，请在系统设置中允许或手动配置 HTTP/SOCKS 代理为 127.0.0.1:{port}"
                )));
            }
        }
        guard.active = true;
        Ok(guard)
    }

    fn restore(&mut self) {
        if !self.active {
            return;
        }
        self.active = false;
        let service = self.service.clone();
        for (label, state) in &self.previous {
            let (set_flag, state_flag) = match *label {
                "web" => ("-setwebproxy", "-setwebproxystate"),
                "https" => ("-setsecurewebproxy", "-setsecurewebproxystate"),
                _ => ("-setsocksfirewallproxy", "-setsocksfirewallproxystate"),
            };
            if !state.server.is_empty() && state.port > 0 {
                let port_text = state.port.to_string();
                let _ = run_networksetup(&[set_flag, &service, &state.server, port_text.as_str()]);
            }
            if !state.enabled {
                let _ = run_networksetup(&[state_flag, &service, "off"]);
            }
        }
    }
}

impl Drop for SystemProxyGuard {
    fn drop(&mut self) {
        self.restore();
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

#[cfg(test)]
mod system_proxy_tests {
    use super::*;

    #[test]
    fn parses_default_interface() {
        let output = "   route to: default\ninterface: en0\n    gateway: 192.168.0.1\n";
        assert_eq!(parse_default_interface(output).as_deref(), Some("en0"));
        assert_eq!(parse_default_interface("no interface"), None);
    }

    #[test]
    fn parses_network_service_order() {
        let output = "An asterisk (*) denotes that a network service is disabled.\n(1) USB 10/100/1000 LAN\n(Hardware Port: USB 10/100/1000 LAN, Device: en7)\n\n(2) Wi-Fi\n(Hardware Port: Wi-Fi, Device: en0)\n\n(*) Disabled Service\n(Hardware Port: Ethernet, Device: en9)\n";
        let services = parse_networkserviceorder(output);
        assert_eq!(services.len(), 2);
        assert_eq!(
            services[0],
            ("en7".to_string(), "USB 10/100/1000 LAN".to_string())
        );
        assert_eq!(services[1], ("en0".to_string(), "Wi-Fi".to_string()));
    }

    #[test]
    fn parses_nwi_interfaces_skips_vpn_tunnels() {
        let output = "Network information\n\nIPv4 network interface information\n   utun4 : flags      : 0x7 (IPv4,IPv6,DNS)\n   en0 : flags      : 0x5 (IPv4,DNS)\n   en6 : flags      : 0x2 (IPv6)\n";
        assert_eq!(parse_nwi_interfaces(output), vec!["en0".to_string()]);
    }

    #[test]
    fn parses_proxy_state_output() {
        let state = parse_proxy_state(
            "Enabled: Yes\nServer: 127.0.0.1\nPort: 7890\nAuthenticated Proxy Enabled: 0\n",
        );
        assert!(state.enabled);
        assert_eq!(state.server, "127.0.0.1");
        assert_eq!(state.port, 7890);
        let off = parse_proxy_state("Enabled: No\nServer: \nPort: 0\n");
        assert!(!off.enabled);
        assert_eq!(off.port, 0);
    }
}
