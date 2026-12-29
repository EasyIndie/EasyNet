# Architecture and module boundaries

Read this before adding a feature; it keeps changes localized and keeps agent
context small. Canonical instructions are in [AGENTS.md](../AGENTS.md).

## Layers

```text
app/ui (shared NSH TSX)  -> host.call bridge -> app/macos | app/ios | app/android
                                                   |
                                        core (Rust management core)
                                        /        |         \
                               inventory/   cloud/dns    backup/costs
                               remote/deploy/engine
                                                   |
                              server/ (Bash data plane on VPS, root via SSH)
```

1. **server/** — server-side Bash data plane. It owns deployment, protocol
   plugins, Edge/Nginx, certificates, subscriptions and the `easynet` ops CLI.
   It must keep running if any management client disappears. `scripts` is only a
   compatibility symlink to `server/` (remote path `/opt/easynet/scripts` stays
   fixed for upgrades). Retained protocols share `server/core/protocol.sh` for
   pins, version/capability metadata, install/configure/start/restart/stop,
   validation, health, export and uninstall dispatch. Add protocol = new
   `server/protocols/<name>/` with the manifest + `lifecycle.sh` + `health.sh`
   + deploy/export/uninstall/render scripts; test with the lifecycle contract in
   `tests/test_protocol_lifecycle.bats`.
2. **core/** — single Rust management core and `easynet-controller` CLI. It owns
   local state, SSH/trust, deploy orchestration, profile storage, engine
   preparation/run, backup/restore, cost ledger, cloud providers and DNS.
   - `core/src/cloud/` — `Provider` trait + registry (`provider(dirs, name)`);
     new cloud = implement the trait and register it. Never expose API keys.
   - `core/src/dns.rs` — DNS automation providers; currently Cloudflare.
     Cloudflare OAuth client configuration, PKCE helpers and callback
     validation live here; hosts only present the login browser and pass the
     loopback callback back to `dns.oauth_begin` / `dns.oauth_complete`.
   - `core/src/profiles/` — imported subscription storage, fetch, format
     parsing/protocol filtering and sing-box rendering (see
     `docs/design/client-profiles.md`), separate from server inventory.
   - `core/mobile-bridge/` — shared JSON-in/JSON-out application service API
     (`cloud.*`, `cost.*`, `backup.*`, `dns.*`, `server.*`,
     `subscription.server_links`, `vpn.prepare`, `ssh.*`, `deploy.start`,
     `profiles.*`) used by all three hosts (iOS, Android and macOS). The macOS
     host only keeps platform-specific Network Extension/menu bar/QR/clipboard
     adapters and forwards every other bridge call to this shared service.
     Deploy calls on all three hosts use `call_json_with_events` (iOS FFI and
     Android JNI expose the same event callback) for coalesced live log
     streaming. Apple hosts additionally share `app/shared/apple/VPNTunnelContract.swift`,
     `app/shared/apple/PacketTunnelProvider.swift`, and the C OAuth navigation policy
     `app/shared/apple/cloudflare_oauth_policy.m` (Swift wrapper
     `CloudflareOAuthPolicy.swift` for iOS, direct C calls for macOS). Bundle IDs
     are unified as `com.easynet.app` / `com.easynet.app.tunnel` across iOS and
     macOS for one App Store Connect record.
     `scripts/check_version_consistency.sh` and `tests/test_bridge_contract.bats`
     guard capability/host drift.
   - `core/src/store.rs` — transactional SQLite metadata store `state.db`
     (mode 0600) for small mutable registries (costs, access domains, server
     DNS bindings, cloud instance metadata and account metadata).
     Legacy pre-0.9 JSON files are imported once and removed; secrets remain
     encrypted files under the secret store.
   - `core/android-jni/` and `core/ios-ffi/` are thin wrappers around
     `mobile-bridge`; both expose the shared event-streaming entry point.
3. **app/** — thin clients: shared `app/ui` TSX + platform hosts.
   - `app/macos` — Rust NSH `AppView` host + Network Extension System Extension
     (`com.easynet.app.tunnel`) using the shared `app/shared/apple` provider
     and libbox; no root helper. Bundle ID is shared with iOS
     (`com.easynet.app`) for one App Store Connect record. The host also owns the macOS status bar item
     (connection state, connect/disconnect, reopen main window) and in-process
     pasteboard bridge.
   - `app/ios` — Swift `NshAppView` host + Packet Tunnel/libbox extension using
     the same shared provider, linking `libeasynet_core_ios.a`.
   - `app/android` — Kotlin `NshView` host + `VpnService`/libbox, linking JNI.
   - UI code never builds engine-specific configs; it calls bridge methods and
     renders generic server/cloud/cost/backup/DNS/VPN state.
4. **tests/** — Bats tests for `server/`; Rust tests live next to core code;
   `app/ui` has `nsh test` headless tests.
5. **tools/spikes/** — historical spikes and vendor build helpers
   (NSH/Libbox/Kotlin artifacts are gitignored).

## Dependency rules

- UI -> host bridge -> core -> SSH -> server. No UI code speaks SSH or builds
  sing-box/Clash configs.
- `server/` does not depend on `core/` or any app.
- Shared management behavior belongs in `core/` or `core/mobile-bridge`; hosts
  only adapt platform APIs (AppView/NshView, VPN/TUN, file/key storage, threads).
- Provider integrations (cloud/DNS) are isolated modules behind traits; adding a
  provider must not change the CLI/UI/bridge contract.
- Secrets stay outside the repository in local state files mode 600
  (`<state>/providers/`, `<state>/dns/`, `<state>/ssh/`) or environment variables.
  iOS excludes the state root from device backups and applies file protection;
  Android sets `allowBackup=false`. Sensitive files (SSH keys, API keys/tokens,
  profiles/subscriptions) are encrypted at rest with XChaCha20-Poly1305 using a
  per-install master key stored in iOS/macOS Keychain or Android Keystore
  (AES-GCM-wrapped); plaintext legacy files are migrated on startup. CLI/headless
  use can provide the same key via `EASYNET_STATE_KEY` (64 hex chars or base64).

## State layout (local)

```text
<state>/inventory/          SQLite inventory (schema shared with CLI/apps)
<state>/state.db            transactional SQLite metadata store (0600): costs,
                            access domains, server DNS bindings, cloud/account
                            metadata; legacy JSON migrated
<state>/known_hosts         app-owned trusted SSH host keys
<state>/profiles/<id>/      singbox, clash, sub (owned server profiles)
<state>/subscriptions/      imported subscription profiles (see docs/design/client-profiles.md)
<state>/ssh/                SSH key(s), private key encrypted, .pub plaintext
<state>/backups/<server>/   .tar.gz + manifest.json, mode 600
<state>/providers/          cloud/DNS API keys/config, encrypted at rest, mode 600
<state>/cloud/              legacy cloud metadata only (imported into state.db)
<state>/.lock files         advisory flock files for large profile/file stores
```

## Shared UI modules

`app/ui/App.tsx` is the view shell (tabs, navigation and section rendering).
Shared state and derived values live in `state.ts`, pure formatting/error
localization in `env.ts`, API actions in `actions.ts`, UI primitives in
`components.tsx`, navigation chrome in `navigation.tsx`, terminal-log parsing
in `terminal.tsx`, QR/profile helpers in `profiles.tsx`, and API payload types
in `types.ts`. Components never construct engine configs or shell commands.

## Adding things

- **Bridge method/UI panel**: implement in `core/mobile-bridge/src/lib.rs` (or
  core module first), register in macOS host's shared bridge list, add to
  `app/ui/nsh.json` capabilities, call from `app/ui/App.tsx`, add mock handler in
  `app/ui/App.test.tsx`, run `nsh check` + `nsh test`. iOS/Android inherit the
  bridge method through `mobile-bridge`; if it streams events, use
  `call_json_with_events` / the FFI/JNI event callback and coalesce large log
  chunks in the host before sending `deploy.log`.
- **Server protocol**: `server/protocols/<name>/` + Bats tests + dry-run/real
  pinned client validation when client rendering changes.
- **Design decisions**: only language/framework/engine/storage/protocol
  boundaries get short ADRs in `docs/adr/`; runbooks and deployment details live
  in `docs/runbooks/` and `docs/deployment.md`.
