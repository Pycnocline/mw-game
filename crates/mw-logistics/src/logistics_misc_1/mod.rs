//! Misc logistics group 1 (`logistics-misc-1`): link tabs, the filter card,
//! frequency storage, the zone relay, the dispatch console limits and the
//! mass vaults and tanks with their upgrade kits.
//!
//! Integer arithmetic only; every rule is driven by the caller's game time.
//! Cargo is never destroyed: what a receiver refuses goes back to the source.

mod dispatch;
mod storage;
mod tabs;

pub use dispatch::*;
pub use storage::*;
pub use tabs::*;
