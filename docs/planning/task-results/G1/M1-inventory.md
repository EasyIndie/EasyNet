# M1-inventory result — runnable local target inventory

2026-10-18; **verified within Inventory-v1 only**, independently accepted by
`inventory_contract_review` (gpt-6.1-sol high). Implementation:
`inventory_impl` (gpt-6.1-sol medium); root handled dependency/CI/docs and execution.
Base `60acd2a`; all work remains on `codex/feature/self-hosted-byos-byoc`.

## Delivered behavior

Controller now supports explicit private state initialization and target
add/list/update/remove. Existing `--version` remains. Two-target persistence,
strict decoded field names/duplicate keys, opaque references, bounded snapshots,
generation CAS and fixed redacted errors are implemented. Ordinary inventory
grants no trust, credential resolution, remote owner or execution approval.

The selected bundled SQLite driver/build/runtime and local permissions/ACL
contract are in [Inventory-v1](../../contracts/inventory-v1.md). No lab adapter was
copied as production. WAL/sidecar/corrupt/future/physical-schema/type/unsafe-path
states are preserved and refused; no implicit recovery, initialization or repair.

## Actual verification

- Environment: macOS **27.0.1 arm64**, ordinary UID; SHA-verified Go **1.27.2**;
  fixed `go-sqlite3 v1.14.52`/SQLite **3.53.4**, extension loading compiled out
  and connection-verified. `go mod verify`: all modules verified.
- `make -C controller check` with binding's isolated caches: formatting and both
  Go test packages passed (`main` 0.629s, `inventory` 1.204s). Timings are execution
  facts, not product progress or cost/effort comparisons.
- Actual SQLite CRUD/reopen, two-target isolation, three unchanged reads,
  independent-process CAS, strict model/physical schema, sidecar and WAL-header
  refusal, modes/links/ACL checks passed. Permission tests only modify owned
  synthetic fixtures and remove their test ACLs before cleanup.
- A separate development artifact was built, then independent CLI processes ran
  init, add two example.com targets, update one, remove one, read/reopen,
  stale-generation/alias/duplicate/init-overwrite refusals and three pure reads.
  Two actual CLI processes competed at generation 4: one winner, one conflict;
  final complete generation 5. Directory 0700, files 0600 confirmed.
- Real fd1 closed-pipe subprocess passed: fixed `commit-unknown`, exit 1, then
  successful reread of the committed initialization. The ordinary failing-writer
  test alone had not covered Go SIGPIPE behavior.
- COMMIT/rollback/close confirmation-loss injection preserved conservative error
  classification and allowed explicit reread. These tests execute actual local
  transactions but simulate lost confirmations; they are **not native I/O fault,
  disk-full, power-loss or crash qualification**.
- All 12 frozen application/test/support hashes remained unchanged through
  successful tests and separate CLI execution. The independent review accepted
  M1 and the limits below. `git diff --check` passed.

After execution, README wording was clarified to say remote CI is only configured;
that documentation hash was updated. Executable/test hashes remained unchanged.

Execution records remain in this task's owned temporary runtime:
`/private/tmp/easynet-inventory.iCT6Tq/unit-repair1.log` and `cli-result.json`.
They are local evidence, not durable release artifacts or runtime authority.

## Repairs and limits

First actual run compiled but all initialization tests refused ordinary paths.
Official Apple source confirmed that absent ACL properties produce NULL/ENOENT;
the repaired helper accepts absence only after successful `lstatx_np` and an
explicit successful property query. Real query failures remain fail-closed.
First repair and independent review were followed by the passing run above.

Static review also corrected exact JSON field names, pre-SQLite rollback-mode
header checks, rollback/close uncertainty and the single-connection pool close
path. No guardian, receipt layer or native-lab behavior was added.

**Not qualified:** full ADR-005/G1/G2 or MVP; journal/crash recovery, migrations,
backup/import/export, other OS/filesystem/ABI combinations, live cross-UID or
adversarial same-UID races, signing/update/distribution. The Linux/macOS CI matrix
is configured but **was not remotely run**. No real credential, SSH, VPS,
GUI/engine/system-VPN or R3 operation occurred. Historical task gates are not
automatically marked complete by this vertical package.
