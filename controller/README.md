# EasyNet Controller — internal inventory increment

The controller is an internal development increment of the management GUI/VPN
MVP. It is not the complete MVP. Ordinary inventory is initially limited to
**macOS arm64**; other targets refuse state operations before filesystem changes.
No credential lookup, SSH, deployment, GUI, VPN or network operation is provided
by this increment. Existing `--version` is retained.

Use the pinned Go **1.27.2** toolchain and a native C compiler/SDK. The reviewed
driver is `github.com/mattn/go-sqlite3 v1.14.52`, with bundled SQLite **3.53.4**.
Build with `CGO_ENABLED=1` and `-tags sqlite_omit_load_extension`; the application
refuses an unqualified SQLite version/options. Do not use `libsqlite3`. Required
third-party notices are in [THIRD_PARTY_NOTICES](THIRD_PARTY_NOTICES).

Download the exact go.mod/go.sum dependency once using Go's proxy and checksum
database, then checks run offline:

```sh
GOTOOLCHAIN=local GOPROXY=https://proxy.golang.org GOSUMDB=sum.golang.org go mod download
make check
```

Make supports `GO`, `GOFMT`, `GOCACHE`, `GOMODCACHE`, `GOPATH`, `TMPDIR` overrides.
It exports `GOENV=off`, `GOTOOLCHAIN=local`, `GOWORK=off`, `GOPROXY=off`,
`GOSUMDB=off`, `CGO_ENABLED=1`. Tests use owned temporary files only. Controller CI
is configured to check Linux builds and macOS arm64 inventory; Linux build success does not grant
Linux storage qualification. Remote CI results must be reported separately.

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
