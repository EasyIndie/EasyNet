# EasyNet Controller — inventory and read-only SSH increment

The controller is an internal development increment of the management GUI/VPN
MVP. It is not the complete MVP. Ordinary inventory is initially limited to
**macOS arm64**; other targets refuse state operations before filesystem changes.
An explicit, one-operation SSH observe/probe is also available on that platform.
There is no deployment, GUI, VPN, persistent trust or credential store in this
increment. Existing `--version` is retained.

Use the pinned Go **1.27.2** toolchain and a native C compiler/SDK. The reviewed
driver is `github.com/mattn/go-sqlite3 v1.14.52`, with bundled SQLite **3.53.4**.
Build with `CGO_ENABLED=1` and `-tags sqlite_omit_load_extension`; the application
refuses an unqualified SQLite version/options. Do not use `libsqlite3`. Required
third-party notices are in [THIRD_PARTY_NOTICES](THIRD_PARTY_NOTICES).

Download the exact go.mod/go.sum dependency once using Go's proxy and checksum
database, then checks run offline:

```sh
GOTOOLCHAIN=local GOPROXY=https://proxy.golang.org GOSUMDB=sum.golang.org \
  go mod download github.com/mattn/go-sqlite3@v1.14.52 golang.org/x/crypto@v0.58.0 golang.org/x/sys@v0.49.0
make check
```

Make supports `GO`, `GOFMT`, `GOCACHE`, `GOMODCACHE`, `GOPATH`, `TMPDIR` overrides.
It exports `GOENV=off`, `GOTOOLCHAIN=local`, `GOWORK=off`, `GOPROXY=off`,
`GOSUMDB=off`, `CGO_ENABLED=1`. SSH tests use owned temporary Unix sockets,
in-memory keys and synthetic SSH servers on loopback port 0; they never execute
the command through a system shell or contact a real VPS or personal agent.
Controller CI is configured to check Linux builds and macOS arm64 inventory/SSH;
Linux build success does not grant Linux runtime qualification. Remote CI results
must be reported separately.

Build an internal artifact outside the repository and use an explicit new state
directory. The selected directory is dedicated to the two inventory files:

```sh
demo_root=$(mktemp -d /private/tmp/easynet-inventory-demo.XXXXXX)
CGO_ENABLED=1 GOTOOLCHAIN=local go build -mod=readonly -tags sqlite_omit_load_extension \
  -o "$demo_root/controller" ./cmd/easynet-controller
"$demo_root/controller" --state-dir "$demo_root/state" init
"$demo_root/controller" --state-dir "$demo_root/state" target add --expected-generation 0 <<'JSON'
{"id":"example","kind":"ExistingServer","ssh":{"host":"existing.example.com","port":22,"user":"root"},"credentialRef":"cred_example","privilege":{"mode":"effective-root"}}
JSON
"$demo_root/controller" --state-dir "$demo_root/state" target list
"$demo_root/controller" --state-dir "$demo_root/state" target remove example --expected-generation 1
```

`target update ID --expected-generation N` also reads one complete target JSON.
Only a matching generation changes state; a stale generation refuses. References
are syntactic identifiers, not proof that a credential exists. Inventory grants
no host trust, remote ownership, approval or permission to execute.

Init refuses existing directories. Normal opens never initialize, migrate,
repair permissions or recover journals. Preserve corrupt/unknown-version state
or any journal/WAL/SHM file and stop; this increment has no authorized recovery
mechanism. On `commit-unknown`, explicitly list/reconcile before another intent;
never retry automatically. Keep state private (0700 directory, 0600 files).

[Inventory-v1](../docs/planning/contracts/inventory-v1.md) records schema, input
bounds, platform/location/ACL checks, error/commit semantics, read-purity evidence
requirements and remaining crash/recovery/backup/distribution qualification.

## One-operation SSH

`ssh observe ID --expected-generation N` performs key exchange and returns an
**untrusted observation**, stopping before authentication. It does not enroll a
host. `ssh probe` requires all bindings and confirmations explicitly:

```text
easynet-controller --state-dir /absolute/private/inventory ssh observe example --expected-generation 1
easynet-controller --state-dir /absolute/private/inventory ssh probe example --expected-generation 1 --credential-ref cred_example --expected-host-key-sha256 SHA256:<independently-checked-host-fingerprint> --confirm-host-key --agent-socket /absolute/private/agent/socket --agent-key-sha256 SHA256:<selected-key-fingerprint> --allow-agent-confirmation
```

Replace placeholders with canonical fingerprints from the intended test setup.
The socket must belong to the current user under a private 0700 directory.
There is no ambient `SSH_AUTH_SOCK`, key-file, SSH config, Keychain or known-hosts
lookup. The supplied host pin is checked before the socket is contacted; only the
selected Ed25519 key can sign. A generic agent may show its own confirmation UI;
the required flag allows that possibility for this request only.

Probe sends only `LC_ALL=C /usr/bin/id -u`, accepts one canonical UID line and
returns bounded JSON without remote output. Both commands default to five seconds
and accept `--timeout D` up to 15 seconds. They capture the requested inventory
generation without modifying it. Any possible exec followed by lost confirmation,
timeout or output failure returns `probe-outcome-unknown`; never automatically
retry. This is not a deployment approval or durable trust/credential lifecycle.

The pinned SSH dependencies are `golang.org/x/crypto v0.58.0` and
`golang.org/x/sys v0.49.0`. [SSH-transport-v1](../docs/planning/contracts/ssh-transport-v1.md)
records bounds and remaining qualification, including real Ubuntu/VPS behavior,
personal agent qualification, production credential/trust lifecycle and GUI/VPN.
Long-lived/background SSH use also remains gated on the fixed library's internal
failure-path resource reclamation; synthetic protocol tests cannot establish
leak-free behavior against every malicious authentication peer.
