# Inventory-v1 — M1 controller vertical increment

2026-10-18; accepted by root after independent R Sol high review. Implements the
first internal increment of the accepted GUI/VPN MVP, not its launch gate.
This successor replaces the example-only ServerTarget envelope for this package;
ADR-004/005 boundaries and all unqualified recovery/platform gates remain.

## Product surface

Only ordinary-user **darwin/arm64** inventory operations are supported initially.
Other build targets return `unsupported-platform` before creating state. Go is
1.27.2. CLI has no implicit home directory, credential lookup, network or deployment:

```text
easynet-controller --state-dir /absolute/private/directory init
easynet-controller --state-dir /absolute/private/directory target list
easynet-controller --state-dir /absolute/private/directory target add --expected-generation N
easynet-controller --state-dir /absolute/private/directory target update ID --expected-generation N
easynet-controller --state-dir /absolute/private/directory target remove ID --expected-generation N
```

Add/update read exactly one target JSON from bounded stdin (64 KiB); all commands
produce one bounded JSON snapshot on success. Existing `--version` remains.
Errors are fixed codes without input values, filesystem paths, SQL or raw errors.
After COMMIT may have occurred, errors including output failure mean
`commit-unknown`; explicitly read/reconcile before another intent, never auto retry.

The target has exactly `id`, `kind: ExistingServer`, `ssh: {host,port,user}`,
`credentialRef`, and `privilege`. Follow the restricted syntax in
[the example contract](server-target.md); CloudServer, IPv6, aliases/jumps and
secret fields remain unsupported. Credential references are only syntactic
`cred_` identifiers, never resolved or treated as proof of existence or binding.
Opaque syntax cannot prove an arbitrary string is not secret. No inventory import
grants trust, authorization, ownership or deployment approval.

Strict decoding rejects null, unknown/missing fields, duplicate/escaped-duplicate
keys at any level, invalid UTF-8, trailing JSON and noninteger numbers. Snapshot:
`schemaVersion:1`, integer `generation` in 0..2^63-2, sorted unique `targets`
(0..128 entries), canonical JSON at most 1 MiB. Init explicitly creates an empty
generation 0. Add/update/remove CAS the entire generation and increment once.
Existing add, missing update/remove, ID changes and identical update refuse.
At the generation ceiling mutation refuses without overflow or any write.

## SQLite dependency and storage

Select [mattn/go-sqlite3 v1.14.52](https://github.com/mattn/go-sqlite3/tree/v1.14.52),
commit `b0be46fa28d17ee0b65c79774ac0dad84b6db068`, module sum
`h1:wVbm2Qnf4OXkqhBTSPuCRZDRnxfbVrrmiCEroVdog8U=`; bundled SQLite **3.53.4**.
Its go.mod has no transitive modules. MIT license and SQLite public-domain notice
must accompany distribution. Reviewed alternative: modernc pure-Go avoids CGO but
introduces a different generated runtime/dependency closure; not selected for this
bounded increment. No size/performance/security superiority claim.

CGO and a native compiler/SDK are now required; use `sqlite_omit_load_extension`,
no `libsqlite3` build tag. Every actual connection checks the exact SQLite version
and `OMIT_LOAD_EXTENSION`, so unqualified builds fail closed. The system SQLite,
the earlier lab adapter and later OS/ABI variants gain no qualification here.

Keep one canonical JSON BLOB plus strict typed schema/generation headers in one
fixed STRICT table. Verify exact physical schema, one row, SQLite storage classes,
header/body agreement, canonical bytes and integrity before mutation. Fixed SQL
only; no normalized entities, user SQL, WAL, migrations or startup repair.
Unknown/future/corrupt storage preserves original bytes and refuses use.

The dedicated directory contains only `inventory.db` and `inventory.lock`.
Explicit init requires a nonexistent final directory; no overwrite/reinitialization.
Directory 0700, files 0600, current UID, no symlinks, files single hard link;
absolute clean paths without NUL. Safe root/current-user ancestors are checked;
world-writable ancestors require root-owned sticky directories. Check ACLs using
Darwin ACL APIs: state objects reject allow entries; ancestors reject writable
allow entries, including write/append/add-file/add-subdirectory/delete/delete-child,
write-attributes/write-extattrs/write-security/change-owner; unknown permissions
refuse. Deny-only ACLs are accepted, errors/unknown fail closed. No chmod
repair or ACL removal. This is not protection against adversarial same-UID VFS
races, compromised ancestors or hardware/filesystem failure.

Hold the original directory and existing stable lock, bounded flock wait, and
recheck identity/location after locking and before each actual connection. Read
operations never create lock/state. Before every SQLite Open/connection, reject
any journal/WAL/SHM or other unexpected file, preserve it and return recovery-required.
Use URI-encoded fixed mode=ro/rw, never immutable or user-supplied DSN parameters.
Database size is bounded. Reads diagnose first via a single read-only connection;
writers validate read-only before RW, then BEGIN IMMEDIATE and generation CAS.

Production driver differs from raw-C lab: its connect initializes connection-local
busy_timeout, locking_mode=NORMAL and synchronous=FULL even for mode=ro. This is
explicitly accepted subject to three real file-purity checks (names/bytes/modes/
generation, atime excluded), not reuse of the lab's no-PRAGMA reader assertion.
Reader adds no persistent PRAGMA. Writer sets and queries DELETE journal,
synchronous=EXTRA and fullfsync=ON before its transaction. Connections, statements
and locks close on all paths; commit/close uncertainty is never definite failure.

## Bounded implementation and verification

One ready vertical package `M1-inventory`, incorporates model/persistence/CRUD
acceptance from G1-01.*; their original full migration/recovery gates are retained.
Root maintains a package binding and result rather than opening micro-cards.
Allowed application files: `controller/internal/inventory/model.go`, `store.go`,
and `controller/cmd/easynet-controller/main.go`; tests: corresponding
`model_test.go`, `store_test.go`, `main_test.go`. Necessary go.mod/go.sum,
Makefile, controller README/LICENSE notices and existing controller CI may change.
This explicitly replaces the old example-card 200-line/2-test suggestion for
this reviewed vertical package; no unrelated implementation or native lab edits.

Verify strict positive/negative model cases; real SQLite CRUD/reopen/two-target
isolation; three unchanged reads; corrupt/future/extra schema/sidecar/path/mode/
link/ACL refusals with preserved bytes; actual process CAS race; rollback on
precommit failure and conservative commit/output failure mapping. Build and run
separate CLI processes using only example.com inputs under an owned temporary
directory. Root executes reviewed tests with pinned toolchain and offline module
cache. Source worker may format, not run network/engine/native lab actions.

Remaining fail-closed gates: journal recovery/provenance, crash/power-loss/disk-full,
backup/export/import/migration, other platforms and filesystem/ABI variants,
cross-UID/adversarial same-UID safety, signing/update/distribution. This increment
must not be reported as complete ADR-005, G1, G2, real credential/SSH or GUI/VPN.
