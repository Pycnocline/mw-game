//! Reference: the map refresh as it was before dirty columns. Every frame re-reads the
//! next `budget` columns of the square, block by block, whether or not anything changed.
//! Kept only to compare results and cost.

use mw_coord::coord;
use mw_map::{color_of, Column};
use mw_world::{BlockAccess, BlockPos, BlockRegistry, World, AIR};
use std::collections::HashMap;

/// Columns remembered by the reference, one map entry each.
#[derive(Default)]
pub struct FullScan {
    pub cols: HashMap<(i32, i32), Column>,
    cursor: usize,
}

impl FullScan {
    pub fn scan(
        &mut self,
        world: &World,
        reg: &dyn BlockRegistry,
        center: (i32, i32),
        near_y: i32,
        radius: i32,
        budget: usize,
    ) {
        let side = (radius * 2 + 1) as usize;
        let total = side * side;
        for _ in 0..budget.min(total) {
            let i = self.cursor % total;
            self.cursor = (self.cursor + 1) % total;
            let x = center.0 - radius + (i % side) as i32;
            let z = center.1 - radius + (i / side) as i32;
            if let Some(col) = column(world, reg, x, z, near_y) {
                self.cols.insert((x, z), col);
            }
        }
    }
}

fn column(world: &World, reg: &dyn BlockRegistry, x: i32, z: i32, near_y: i32) -> Option<Column> {
    let mut y = near_y + 80;
    let floor = near_y - 160;
    while y >= floor {
        let Some(b) = world.block(BlockPos::new(coord(x), coord(y), coord(z))) else {
            y = y.div_euclid(16) * 16 - 1;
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
        while depth < 40 {
            yy -= 1;
            match world
                .block(BlockPos::new(coord(x), coord(yy), coord(z)))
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

/// A loaded world seen through [`mw_map_world::BlockSource`], as the hosts do.
pub struct Loaded<'a>(pub &'a World, pub &'a mw_world::Registry);

impl mw_map_world::BlockSource for Loaded<'_> {
    fn block(&self, p: BlockPos) -> Option<mw_world::BlockId> {
        self.0.block(p)
    }
    fn registry(&self) -> &dyn BlockRegistry {
        self.1
    }
    fn is_air(&self, chunk: mw_world::ChunkPos) -> bool {
        self.0
            .chunk(chunk)
            .is_some_and(|c| c.uniform() == Some(AIR))
    }
}
