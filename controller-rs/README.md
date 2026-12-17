# EasyNet Rust core

Rust management core migrated from the Go v0.1 controller (ADR-006 / ADR-004
revision). It owns the local management logic for the upcoming NSH macOS app
(v0.2). The Go `controller/` CLI and tests remain in the tree as the v0.1
behavior reference and are still kept in sync with the shared state format.

## Modules

| Module | Status | Notes |
|---|---|---|
| `inventory` | migrated | strict target JSON, canonical snapshot, generation CAS, protected SQLite store (same schema/files as Go) |
| `privatepath` | migrated | owner/mode/nlink/symlink checks and macOS ACL checks |
| `state` | migrated | state root resolution, `0700` root check, atomic `0600` private writes |
| `remote` | migrated | app-owned `known_hosts` trust, host-key fingerprint fetch, SSH agent/default-key/state-ssh-key auth, command exec/output, shell quoting |
| `deploy` | migrated | read-only preflight, gzipped tar bundle, `.env` parsing/profile forcing, remote upload/deploy/fetch snippets |
| `engine` | migrated | profile formats, `Engine` interface, sing-box proxy (loopback) and TUN config preparation (gVisor stack), check/run |
| CLI (`easynet-controller`) | migrated | parity for `server add/list/remove/trust/check`, `deploy`, `status/logs/restart`, `profile fetch`, `connect`; v0.4 `backup create/list/restore` and `cost add/list/remove` |
| `backup` | v0.4 | local state backup archive/manifest (`state/backups/<server>/`), archive entry validation, remote restore + deploy |
| `costs` | v0.4 | manual VPS cost records in `state/costs.json` (mode 600), decimal-string amounts and currency totals |

Remote SSH uses `ssh2`/libssh2 with vendored OpenSSL (`vendored-openssl`) so the
app/CLI binaries on a clean Mac depend only on system libraries; SQLite is
bundled via `rusqlite` (3.55.0 at the time of migration) with the same on-disk
table and canonical snapshot as Go's SQLite 3.53.4 driver. Both implementations have been verified to read each
other's inventory databases. On Intel macOS the ACL/stat guard uses
`lstatx_np$INODE64`; the full Rust test suite passes on macOS 13.7.8 x86_64 as
well as macOS arm64.

## Build and checks

Requires Rust 1.98+; the inventory store is qualified on macOS arm64/Intel
(x86_64) and Android (POSIX private-path checks; app-sandbox ancestors are
trusted). Android JNI bridge: `controller-rs/android-jni` (`libeasynet_core.so`).

```sh
cd controller-rs
cargo fmt -- --check
cargo clippy --all-targets -- -D warnings
cargo test
cargo build --bin easynet-controller
```

The CLI binary is `target/debug/easynet-controller`. State defaults to
`~/Library/Application Support/EasyNet` (override `--state-dir` or
`$EASYNET_HOME`); the state directory format is shared with Go:

```text
<root>/inventory/{inventory.db,inventory.lock}
<root>/known_hosts
<root>/profiles/<id>/{singbox,clash,sub}
```

## v0.4 operations

```sh
# Backup: exports /opt/easynet/.env, /var/lib/easynet (excluding rollback backups),
# /etc/ssl/easynet-edge, /root/.acme.sh and the protocol config/key files
# (/usr/local/etc/xray, /etc/hysteria, /etc/shadowsocks-rust,
# /etc/amnezia/amneziawg); stores a 0600 archive + manifest (SHA-256, size,
# env keys) under <state>/backups/<server>/.
easynet-controller backup create NAME
easynet-controller backup list NAME

# Restore: validates the archive + checksum, uploads local scripts, extracts the
# backup on the target, runs the server-side deploy and fetches profiles.
easynet-controller backup restore NAME latest --source /path/to/EasyNet [--yes]

# Manual cost records (local costs.json, mode 600; decimal strings, no floats).
easynet-controller cost add --server NAME --amount 5.00 --currency USD \
  --date 2026-12-17 --note "monthly"
easynet-controller cost list [--server NAME]
easynet-controller cost remove ID
```

Verified on the test VPS: after reinstall, restore to a clean target (managed
state/configs/certs removed, services stopped) recreated the deployment with
byte-identical `singbox`/`clash`/`sub` profiles, all services active, HTTPS 200,
and real proxy egress through the restored VPS. The drill also caught and fixed
fresh-host crontab installation under `set -euo pipefail` and the missing
protocol config/key files in the first backup scope.

## Acceptance recorded on the test VPS

- Trust flow: fetched SSH host key, matched `~/.ssh/known_hosts`, recorded a
  `0600` app-owned `known_hosts` entry, and dialed with agent/key auth.
- Read-only `server check`, `profile fetch` (all three client formats),
  `status`, `restart` and `logs` behavior verified against the existing test
  deployment.
- `deploy --profile compat` uploaded scripts/.env and ran the server-side
  deployment successfully; re-fetched `singbox`/`clash`/`sub` were byte-identical
  to the prior deployment, and `sing-box check` passed.
- `connect` ran a real sing-box proxy; traffic returned the test server's egress
  IP, and Ctrl-C cleanly stopped sing-box with no leftover process.
