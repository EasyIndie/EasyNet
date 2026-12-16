//! EasyNet management core.
//!
//! The Rust core is migrating module by module from the Go v0.1 controller.
//! `inventory` is the first migrated module and preserves the on-disk SQLite
//! format written by the Go implementation.

pub mod inventory;
pub mod privatepath;
