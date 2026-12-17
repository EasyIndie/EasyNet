# AGENTS.md

Shared repository guidance for any AI coding agent. Tool-specific files (for
example `CLAUDE.md`) reference this file instead of keeping their own copy.

## Start here

1. Read this file, `README.md`, `CONTRIBUTING.md` and [docs/roadmap.md](docs/roadmap.md).
2. Check `git status --short`. Preserve unrelated user changes and untracked files.
3. The user's current request sets the scope. The roadmap says what comes next;
   it is not permission to start later milestones on your own.
4. Run the checks that fit the change and report what ran, what failed and what
   was not verified.

## Repository map

- `scripts/`: the server-side Bash tool (deploy, protocol plugins, Edge,
  subscriptions, `easynet` ops CLI). It runs **on the VPS as root**.
- `controller/`: the Go v0.1 core of the local management app (inventory, SSH,
  remote deploy, profile fetch, client engine), kept as the behavior reference
  until the Rust migration completes.
- `controller-rs/`: the migrated Rust core (`inventory`, `privatepath`, `state`,
  `remote`, `deploy`, `engine`, and the `easynet-controller` CLI). The future GUI
  is a thin layer over this core; Go `controller/` remains the v0.1 reference.
- `app/`: NSH TSX UI (`app/ui`) + Rust macOS host/helper (`app/macos`, v0.2,
  NSH requires macOS 14+; `package.sh` builds `EasyNet.app`) and Kotlin Android
  host (`app/android`, v0.3, shared UI + Rust JNI core + libbox).
- `tests/`: Bats tests for `scripts/`; Go tests live next to the Go code.
- `docs/`: operational docs, [roadmap](docs/roadmap.md) and [ADRs](docs/adr/).
- The directory `scripts/protocols/wireguard/` deploys **AmneziaWG**, not native
  WireGuard. `easynet ssh` reports local SSH hardening state on the server.

## How we work

- Deliver user-runnable behaviour in small increments. A change is done when it
  has tests that fit its risk and a short note in `CHANGELOG.md` when user-visible.
- No task-card, model-routing, usage-audit or "qualification" scaffolding. Write
  an ADR only for a real, hard-to-reverse choice (language, framework, engine,
  storage format), and keep it short.
- Work on the current feature branch; merge to `main` at each roadmap milestone
  after its acceptance checklist passes. Bug fixes to the shipped Bash tool go on
  their own branch from `main`.
- Timebox investigations (about one day). If something does not converge after
  two attempts, stop and bring the options to the user instead of adding tooling.

## Invariants (do not break)

- No real deployment domains, IPs, subscription paths or secrets in the repo;
  use `example.com`. Keep `.env` mode 600 locally and on servers.
- Test VPS uses profile `compat`; production uses `balanced`. No production
  change before the test VPS accepts it.
- Never run deploy, uninstall, firewall, SSH-hardening or VPS acceptance scripts
  on the development machine. The Go core may run them **remotely** over SSH only
  against a server the user explicitly named and confirmed.
- Preserve metadata v1, the existing CLI and subscription formats.
  `metadata_write()` does not validate; validation is separate.
- Changed client rendering needs validation with a pinned real client
  (`sing-box check` etc.). Fast Bats excludes network/client tags and is not
  full acceptance.
- Bash: ShellCheck clean (style level), `set -u` safe expansions, downloads are
  pinned and checksum-verified.
- Routing rule builds stay manual. Server data plane must keep working without
  the management app. Do not reintroduce default third-party website reverse
  proxying in Edge.
- The Go core keeps client engines behind the `engine` interface; UI code never
  builds engine-specific config (see ADR-006).

## Commands

```sh
bash tests/run_all_tests.bash                 # fast Bats (no network/client tags)
shellcheck --rcfile=.shellcheckrc --shell=bash --severity=style scripts/
cd controller && make check                   # gofmt + go test (Go 1.27+, CGO on)
```

More detail on the Bash side: [docs/agent-development-reference.md](docs/agent-development-reference.md).
