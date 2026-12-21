//! Column-data map tiles for the web map.
//!
//! A tile is 64 x 64 cells. Every cell is two bytes: a palette index and a
//! height relative to the tile base. Level 0 has one block per cell; each
//! further level (up to [`MAX_LEVEL`]) merges 2 x 2 cells, so a level-4 cell
//! covers 16 x 16 blocks. Tiles are built from a [`mw_map::MapSource`] or from
//! the four child tiles, encode to bytes deterministically, and never contain
//! cells the player has not explored once [`mask_unexplored`] ran.
//!
//! The crate has no world dependency: feed it columns, get bytes.
#![forbid(unsafe_code)]
#![warn(missing_docs)]

mod build;
mod dirty;
mod fog;
mod palette;
mod tile;

pub use build::{build_level0, merge};
pub use dirty::{DirtyQueue, TileKey};
pub use fog::{mask_unexplored, FogMap, CHUNK};
pub use palette::{quantize, unquantize, UNKNOWN};
pub use tile::{DecodeError, Tile, MAX_LEVEL, TILE};
