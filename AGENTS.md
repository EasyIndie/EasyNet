# AGENTS.md

Shared repository guidance for any AI coding agent. Tool-specific files (for
example `CLAUDE.md`) reference this file instead of keeping their own copy.

## Start here

1. Read this file, `README.md`, `CONTRIBUTING.md` and [docs/roadmap.md](docs/roadmap.md).
2. Check `git status --short`. Preserve unrelated user changes and untracked files.
3. The user's current request sets the scope. The roadmap says what comes next;
   it is not permission to start later milestones on your own.
4. Read [docs/architecture.md](docs/architecture.md) for layer boundaries before
   adding bridge methods, providers or UI panels.
5. Run the checks that fit the change and report what ran, what failed and what
   was not verified.

## Repository map

```text
server/        server-side Bash data plane (runs on the VPS as root)
core/          Rust management core + easynet-controller CLI
  src/         inventory, remote, deploy, engine, backup, costs, cloud, dns
  mobile-bridge/  shared JSON bridge used by macOS/Android/iOS hosts
  android-jni/    thin JNI wrapper
  ios-ffi/        iOS staticlib + C ABI
app/           client apps
  ui/          shared NSH TSX UI
  macos/       Rust NSH host + privileged sing-box helper (+ package.sh)
  ios/         Swift NShAppView host + Packet Tunnel extension
  android/     Kotlin NShView host + VpnService/libbox
tests/         Bats tests for server/
tools/spikes/  historical UI/embedding/vendor build spikes
docs/          roadmap, ADRs, deployment/client docs, runbooks
```

- `scripts` is a compatibility symlink to `server/` for the deployed
  `/opt/easynet/scripts` layout and older references; use `server/` in new code/docs.
- `server/` is the data plane and must keep running without the management app.
- `core/` is the single management core; the CLI and all app hosts are thin layers
  over it. The old Go `controller/` implementation has been removed.
- `core/mobile-bridge` is the shared JSON bridge for mobile hosts; put shared
  management behavior there rather than duplicating it in platform hosts.
- Legacy `wireguard` metadata refers to AmneziaWG. Preserve shared WireGuard configuration during migration.

## How we work

- Deliver user-runnable behaviour in small increments. A change is done when it
  has tests that fit its risk and a short note in `CHANGELOG.md` when user-visible.
- No task-card, model-routing, usage-audit or "qualification" scaffolding. Write
  an ADR only for a real, hard-to-reverse choice (language, framework, engine,
  storage format), and keep it short.
- Work on a feature branch from `main`; merge to `main` at each roadmap milestone
  after its acceptance checklist passes. Bug fixes to the shipped Bash tool go on
  their own branch from `main`.
- Timebox investigations (about one day). If something does not converge after
  two attempts, stop and bring the options to the user instead of adding tooling.

## Shared NSH UI (`app/ui`)

- Treat the installed NSH version (`nsh --version`; currently 0.10.0) and
  `app/ui/.nsh/types/**` as the API contract. Check official NSH docs/MCP or
  installed skills when available; do not infer NSH APIs from React, CSS,
  SwiftUI or Flutter habits.
- Keep business logic in `core/` / `core/mobile-bridge`; platform hosts stay thin.
  Reuse existing shared primitives (`Section`, `DisclosureSection`, `PrimaryButton`,
  `Field`, `SplitLayout`) and layout tokens in `app/ui/layout.ts`
  (`adaptiveLayout`, `textSize`, `safeAreaPadding`, `formRowStyle`) instead of
  adding platform branches, fixed widths, or a second visual system.
- Before UI changes run `cd app/ui && nsh check && nsh test`. Layout changes must
  add/update multi-viewport assertions in `App.test.tsx` (see
  `docs/design/ux-ui/adaptive-layout.md`); prefer real device/window screenshots
  or layout inspection when available. Headless tests are not real-device visual
  acceptance: report PASS / FAIL / NOT TESTED / BLOCKED honestly and never claim
  an unverified platform passed.
- Prefer existing NSH capabilities over new dependencies or custom frameworks;
  add an official/third-party package only when the installed NSH version and
  target platform support it and the need is concrete.

## Invariants (do not break)

- No real deployment domains, IPs, subscription paths or secrets in the repo;
  use `example.com`. Keep `.env` mode 600 locally and on servers.
- Test VPS uses `compat`, an alias of the standard production profile `balanced`. No production
  change before the test VPS accepts it.
- Never run deploy, uninstall, firewall, SSH-hardening or VPS acceptance scripts
  on the development machine. The management core may run them **remotely** over
  SSH only against a server the user explicitly named and confirmed.
- Preserve metadata v1, the existing CLI and subscription formats.
  `metadata_write()` does not validate; validation is separate.
- Changed client rendering needs validation with a pinned real client
  (`sing-box check` etc.). Fast Bats excludes network/client tags and is not
  full acceptance.
- Bash: ShellCheck clean (style level), `set -u` safe expansions, downloads are
  pinned and checksum-verified.
- Routing rule builds stay manual. Server data plane must keep working without the
  management app. Do not reintroduce default third-party website reverse proxying
  in Edge.
- Client engines stay behind the `engine` interface; UI/platform hosts never build
  engine-specific config (see ADR-006).

## Commands

```sh
bash tests/run_all_tests.bash                 # fast Bats (no network/client tags)
shellcheck --rcfile=.shellcheckrc --shell=bash --severity=style server/
cd core && cargo fmt -- --check && cargo test --workspace
cd app && cargo check                          # macOS host/helper
```

More detail on the Bash side: [docs/agent-development-reference.md](docs/agent-development-reference.md).
