//! Game diet and deterministic local kitchen rules. The caller supplies
//! elapsed in-world time and commits the resulting buffs to the player.
#![forbid(unsafe_code)]
mod buffs;
mod codec;
mod dish;
mod kitchen;
mod pacing;
mod plan;
mod save;
pub use buffs::*;
pub use dish::*;
pub use kitchen::*;
pub use pacing::*;
pub use plan::*;
