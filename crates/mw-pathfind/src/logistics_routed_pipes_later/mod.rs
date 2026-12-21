//! Later routed pipe rules: slot kits, extract / sweep / terminus modules,
//! the network bridge, the hand-held orderer, the desk block and the ledger.
//!
//! Like [`crate::logistics_routed_pipes`] this only turns container state
//! into requests, offers and reasons; route picking and moving cargo stay
//! with the callers. Integer arithmetic, times are game milliseconds.

mod desk;
mod flow;
mod node;

pub use desk::*;
pub use flow::*;
pub use node::*;
