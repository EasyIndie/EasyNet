# EasyNet Controller

The Go core of the EasyNet management app (v0.1, CLI). It manages your own VPS
from your computer: inventory, SSH trust, read-only preflight, remote deployment
of the existing Bash tool (`scripts/`), client config fetch and a local client
engine. A GUI will be a thin layer over the same core ([ADR-006](../docs/adr/ADR-006-client-stack.md)).

Status: development preview. The local inventory runs on **macOS arm64** only.

## Build

Requires Go 1.27.2+ with cgo (bundled SQLite via `github.com/mattn/go-sqlite3`).

```sh
cd controller
go build -tags sqlite_omit_load_extension -o ~/bin/easynet-controller ./cmd/easynet-controller
make check   # gofmt + tests
```

`connect` needs the `sing-box` binary on PATH (`brew install sing-box`) or
`EASYNET_SINGBOX=/path/to/sing-box`.

## Walkthrough (test VPS)

Run from the repository checkout, so `deploy` can find `scripts/`.

```sh
easynet-controller server add test --host vps.example.com          # root login
easynet-controller server add test2 --host vps2.example.com --user ubuntu   # passwordless sudo
easynet-controller server trust test      # shows the host key fingerprint; confirm it
easynet-controller server check test      # read-only preflight, changes nothing
easynet-controller deploy test --env ./test.env --profile compat   # shows a plan, asks to confirm
easynet-controller connect test           # local HTTP/SOCKS5 proxy on 127.0.0.1:7890
easynet-controller status test
easynet-controller logs test hysteria2
easynet-controller restart test all
```

- SSH uses your agent (`SSH_AUTH_SOCK`) or unencrypted `~/.ssh/id_*` keys.
  Host keys are trusted only through `server trust`, stored in the app's own
  `known_hosts`. A changed key is refused.
- `deploy` uploads `scripts/` to `/opt/easynet/scripts`, writes your env file to
  `/opt/easynet/.env` (mode 600, previous kept as `.env.prev`) with
  `EASYNET_PROFILE` forced to `--profile`, runs `scripts/deploy.sh` as root and
  fetches `singbox`, `clash` and `sub` from the web root. The env file must be
  mode 600 locally.
- If the connection drops during `deploy`, `deploy.sh` may still be running on
  the server; check with `status` / `logs NAME deploy`. Re-running `deploy` is
  the supported way to converge.
- `connect` rebinds the proxy inbound to `127.0.0.1` (the server-generated
  config listens on `0.0.0.0` for headless gateways). System-wide VPN (TUN) is
  planned for the macOS app (v0.2).

State lives in `~/Library/Application Support/EasyNet` (override `--state-dir`
or `$EASYNET_HOME`): `inventory/` (SQLite), `known_hosts`, `profiles/<name>/`.

## Layout

| Package | Role |
|---|---|
| `internal/inventory` | server inventory (SQLite, compare-and-swap generations) |
| `internal/remote` | SSH dial, host-key trust, command execution |
| `internal/deploy` | preflight, bundle/env upload, remote command snippets |
| `internal/engine` | client engine interface; `sing-box` implementation |
| `internal/state` | local state layout |
| `cmd/easynet-controller` | CLI |

Third-party notices: [THIRD_PARTY_NOTICES](THIRD_PARTY_NOTICES).
