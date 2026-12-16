# EasyNet Rust core

Rust management core migrating module by module from the Go v0.1 controller
(ADR-006 / ADR-004 revision). The Go `controller/` CLI remains the shipped
behavior reference until the migration is complete.

## Status

- `inventory` — migrated. Strict target decoding, canonical snapshot format,
  compare-and-swap generation checks and the protected SQLite store match the
  Go implementation (same table/schema string, same `inventory.db` and
  `inventory.lock` files, macOS arm64 private-path/ACL checks). Existing Go
  state is readable by Rust and Rust-created state is readable by the Go CLI;
  verified in both directions.
- `privatepath` — migrated local path/object guard used by `inventory`.
- Next modules: `state` layout, `remote` (SSH trust/auth/exec), `deploy`,
  `profile`, `engine`.

## Build and test

Requires Rust 1.98+ on macOS arm64 for the store tests (SQLite bundled via
`rusqlite`, no extension loading API enabled).

```sh
cd controller-rs
cargo fmt -- --check
cargo clippy --all-targets -- -D warnings
cargo test
```

`inventory` writes the same format as `controller/internal/inventory`:
`<state>/inventory/{inventory.db,inventory.lock}`. SQLite is bundled (3.55.0
at the time of this migration); the on-disk schema/canonical snapshot is
unchanged from Go's SQLite 3.53.4 driver.
