//! Voxel world to map columns.
//!
//! [`WorldColumns`] finds the top solid or liquid block of a column through a
//! [`BlockSource`]. A host (desktop single player, dedicated server) wraps its
//! loaded chunks in `BlockSource`; blocks in chunks that are not loaded return
//! `None`, so a map built on this never makes the world generate anything.
#![forbid(unsafe_code)]
#![warn(missing_docs)]

mod marks;
mod store;

pub use marks::{mark_event, mark_height};
use mw_coord::{coord, delta, Coord};
pub use store::{ColumnStore, DecodeError, CHUNK};

use mw_map::{color_of, Column, MapSource};
use mw_world::{BlockId, BlockPos, BlockRegistry, ChunkPos, AIR};

/// Read-only block access over whatever chunks the host has loaded.
pub trait BlockSource {
    /// Block at `pos`, or `None` if its chunk is not loaded.
    fn block(&self, pos: BlockPos) -> Option<BlockId>;
    /// Block definitions, for solidity, liquids and names.
    fn registry(&self) -> &dyn BlockRegistry;
    /// Whether the chunk is loaded and holds nothing but air. Lets a column search
    /// step over the whole chunk; the default never claims that.
    fn is_air(&self, _chunk: ChunkPos) -> bool {
        false
    }
}

/// Blocks searched above `near_y`.
pub const UP: i32 = 80;
/// Blocks searched below `near_y`.
pub const DOWN: i32 = 160;
/// Deepest water measured; deeper water reports this plus one.
const MAX_DEPTH: u8 = 40;

/// Map columns of a [`BlockSource`].
pub struct WorldColumns<'a, B: BlockSource + ?Sized>(pub &'a B);

impl<B: BlockSource + ?Sized> MapSource for WorldColumns<'_, B> {
    fn column(&self, x: Coord, z: Coord, near_y: i32) -> Option<Column> {
        let src = self.0;
        let reg = src.registry();
        let mut y = near_y + UP;
        let floor = near_y - DOWN;
        let mut entered = None;
        while y >= floor {
            let chunk = BlockPos::new(x, coord(y), z).chunk();
            if entered.replace(chunk.y) != Some(chunk.y) && src.is_air(chunk) {
                y = delta(chunk.origin().y, 1);
                continue;
            }
            let Some(b) = src.block(BlockPos::new(x, coord(y), z)) else {
                // Not loaded: skip the rest of this 16-high slab.
                y = delta(chunk.origin().y, 1);
                continue;
            };
            let def = match if b == AIR { None } else { reg.def(b) } {
                Some(d) if d.solid || d.liquid => d,
                _ => {
                    y -= 1;
                    continue;
                }
            };
            if !def.liquid {
                return Some(Column {
                    height: y,
                    color: color_of(&def.name),
                    water: 0,
                });
            }
            let (mut depth, mut bed, mut yy) = (0u8, (y, color_of(&def.name)), y);
            while depth < MAX_DEPTH {
                yy -= 1;
                match src
                    .block(BlockPos::new(x, coord(yy), z))
                    .and_then(|b| reg.def(b))
                {
                    Some(d) if d.liquid => depth += 1,
                    Some(d) => {
                        bed = (yy, color_of(&d.name));
                        break;
                    }
                    None => break,
                }
            }
            return Some(Column {
                height: bed.0,
                color: bed.1,
                water: depth.saturating_add(1),
            });
        }
        None
    }
}

#[cfg(test)]
mod tests;
