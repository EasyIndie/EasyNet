//! Local server inventory bookkeeping. It grants no remote trust.
//!
//! The model and on-disk SQLite format match the Go v0.1 controller:
//! `inventory/inventory.db` holds one canonical JSON snapshot with
//! compare-and-swap generations.

mod model;
mod scan;
mod store;

pub use model::{
    InventoryError, MAX_GENERATION, MAX_INPUT, MAX_SNAPSHOT, Privilege, Snapshot, Ssh, Target,
    decode_target, valid_id,
};
pub use store::{init, list, mutate};
