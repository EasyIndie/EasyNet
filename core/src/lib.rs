//! EasyNet management core.
//!
//! The Rust core is migrating module by module from the Go v0.1 controller.
//! `inventory` is the first migrated module and preserves the on-disk SQLite
//! format written by the Go implementation.

pub mod backup;
pub mod cloud;
pub mod costs;
pub mod deploy;
pub mod dns;
pub mod engine;
pub mod geo;
pub mod inventory;
pub mod operations;
pub mod privatepath;
pub mod profiles;
pub mod remote;
pub mod rule_cache;
pub mod sshkey;
pub mod state;
pub mod store;
