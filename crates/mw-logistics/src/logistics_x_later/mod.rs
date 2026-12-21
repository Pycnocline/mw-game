//! Leftover logistics rules: container lock, one-way pipe and valve, pickup
//! pipe, fluid extractor and filter pipes, face valve, program disk,
//! frequency pouch, and the cosmetic parts (facade, colour band, lamp).
//!
//! Integer arithmetic only; timed parts run on game milliseconds. Nothing
//! here destroys cargo: what a receiver refuses stays with the source.

mod access;
mod flow;
mod ports;
mod skin;
pub(crate) use ports::Epoch;
pub use ports::{Permit, Ports, PORTS};

pub use access::*;
pub use flow::*;
pub use skin::*;
