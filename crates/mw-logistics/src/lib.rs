//! Headless logistics parts: chests, tanks, item lines and fluid lines.
//!
//! Everything is integer based (items, millilitres, milliseconds) and driven
//! only by the caller's game time. Nothing here destroys cargo: when a
//! receiver is full the cargo stays where it was.
//!
//! # Modules
//!
//! | module | role | needs from outside |
//! | --- | --- | --- |
//! | [`store`] | chests, tanks, the [`store::ItemStore`] trait | nothing |
//! | [`changes`] | which chests changed since a host last asked | nothing |
//! | [`belt`] | item line with per-segment service time | an `ItemStore` at each end |
//! | [`fluid`] | fluid line in whole millilitres | a [`store::Tank`] at each end |
//! | [`pump`] | hand, clockwork and motor extraction | [`pump::Power`] for motors |
//! | [`junction`] | splitter and sorter exit choice | the caller says which exits have room |
//! | [`net_tree`], [`tree_link`], [`tree_set`] | scan and run a branching pipe run (forks, sorters) | one `ItemStore` per endpoint |
//! | [`route`] | route finding and channel sharing traits | [`route::Topology`] |
//! | [`tier`] | speed and heat limits from material tier | nothing, rules swap via `PipeRules` |
//! | [`conduit`] | block names, tier and family of each conduit block | a world block registry |
//! | [`conveyor`] | conveyor belt and mechanical arm movement | [`conveyor::Ports`] for what they touch |
//! | [`view`] | read-only cargo placement for drawing | nothing |
//!
//! # Where other modules plug in
//!
//! Dependencies run one way: this crate reads `mw-world` and `mw-power` and
//! nothing reads back into it except through the types below.
//!
//! - **Machines** implement [`port::ItemPort`] (same shape as their own item
//!   hand-off trait) and are wrapped in [`port::Face`]. This crate never
//!   depends on the machine crate.
//! - **Power**: [`grid::MotorPort`] describes a motor as a grid load and
//!   [`grid::Granted`] reads the allocation back as [`pump::Power`]. The grid
//!   owner keeps allocating and settling energy.
//! - **World blocks**: [`voxel::WorldTopology`] turns conduit blocks into a
//!   [`route::Topology`]; [`conduit::ConduitBlocks`] knows which block is which.
//! - **Drawing**: the client reads [`view::place`] and `fill_permille` and does
//!   its own coordinates and colours.
//! - **World tick**: the driver advances every line to the time given by its
//!   `next_event_ms`; stepping by events or all at once gives the same result.
#![allow(missing_docs)] // 待补文档，补完改为 warn，见 Issue 556

use mw_coord::Coord;

pub mod arrow;
pub mod belt;
pub mod changes;
pub mod client;
pub mod conduit;
pub mod conveyor;
pub mod drawer_convert;
pub mod fluid;
pub mod grid;
pub mod junction;
pub mod labeler;
pub mod links;
pub mod logistics_bulk_barrels;
pub mod logistics_bundled_conduits;
pub mod logistics_drawers;
pub mod logistics_drawers_later;
pub mod logistics_early_pipes;
pub mod logistics_machine_covers;
pub mod logistics_machine_covers_later;
pub mod logistics_misc_1;
pub mod logistics_misc_2;
pub mod logistics_misc_3;
pub mod logistics_misc_later;
pub mod logistics_transfer_nodes;
pub mod logistics_x_later;
pub mod net;
pub mod net_tree;
pub mod payload;
pub mod pipes;
pub mod port;
pub mod pump;
pub mod quarry;
pub mod route;
pub mod store;
pub mod tag;
pub mod tag_codec;
pub mod tag_look;
pub mod tag_machine;
mod tank;
pub mod tier;
pub mod tree_link;
mod tree_move;
pub mod tree_set;
pub mod view;
pub mod voxel;
mod watch;

/// Item kind id. Content tables outside this crate give it a name.
pub type ItemId = u32;
/// Fluid kind id.
pub type FluidId = u32;
/// Voxel cell coordinate.
pub type Cell = [Coord; 3];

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
    /// The network next to the machine already has a tag.
    AlreadyTagged,
}
