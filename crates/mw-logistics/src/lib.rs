//! Headless logistics parts: chests, tanks, item lines and fluid lines.
//!
//! Everything is integer based (items, millilitres, milliseconds) and driven
//! only by the caller's game time. Nothing here destroys cargo: when a
//! receiver is full the cargo stays where it was.

pub mod belt;
pub mod conduit;
pub mod fluid;
pub mod grid;
pub mod junction;
pub mod port;
pub mod pump;
pub mod route;
pub mod store;
pub mod tier;
pub mod view;
pub mod voxel;

/// Item kind id. Content tables outside this crate give it a name.
pub type ItemId = u32;
/// Fluid kind id.
pub type FluidId = u32;
/// Voxel cell coordinate.
pub type Cell = [i32; 3];

/// A counted pile of one item kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stack {
    pub item: ItemId,
    pub count: u32,
}

/// Why a transfer moved less than asked. Shown to the player as is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Blocked {
    ReceiverFull,
    SourceEmpty,
    FluidMismatch,
    NoRoute,
    /// Fluid is hotter than the pipe can take.
    TooHot,
    /// Clockwork ran out of turns.
    NeedsWinding,
    /// The motor could not draw energy.
    NoPower,
}
