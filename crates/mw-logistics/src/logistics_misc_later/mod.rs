//! Scattered later logistics rules: list cards, crafting from containers,
//! disposal, special chests and tanks, buffer chests, retriever and fluid
//! transfer nodes, dispatch signals and relays, long-haul links, the press
//! conduit, the panel and the remote windows.
//!
//! Integer arithmetic only, driven by game milliseconds, so slicing time
//! differently gives the same result. Only the disposal bin and sink destroy
//! anything, and only when the player confirms; everything else keeps cargo
//! with the source when a receiver refuses it.

mod chests;
mod craft;
mod dispatch;
mod haul;
mod nodes;

pub use chests::*;
pub use craft::*;
pub use dispatch::*;
pub use haul::*;
pub use nodes::*;
