//! Misc logistics group 2 (`logistics-misc-2`): wide item pipes, wide and
//! quad fluid pipes, the remote port with its locator chip, and the tiered
//! chests with their upgrade kits.
//!
//! Integer arithmetic only, driven by the caller's game time. Pipe numbers
//! come from [`crate::tier::TierRules`] so wide pipes stay in step with the
//! standard ones.

mod chests;
mod pipes;
mod remote;

pub use chests::*;
pub use pipes::*;
pub use remote::*;
