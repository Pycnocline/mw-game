//! Generators whose output follows the terrain around them: water wheels read the
//! liquid next to them. The output is set
//! when the block appears and whenever a block changes nearby or terrain loads, so
//! it depends on the world and never on how often the caller updates.

use super::{PowerBlocks, Terminal};
use crate::solar::FreeModel;
use mw_power::{Grid, Power};
use mw_world::{coord, BlockAccess, BlockId, BlockPos, WorldEvent};

/// How far from a source a changed block can matter.
const REACH: i32 = 1;

impl PowerBlocks {
    /// Count this block as flowing liquid for [`FreeModel::Flow`] sources.
    pub fn register_liquid(&mut self, block: BlockId) {
        self.liquids.insert(block);
    }

    /// Blocks registered as flowing liquid.
    pub(crate) fn liquids(&self) -> &std::collections::BTreeSet<BlockId> {
        &self.liquids
    }

    /// Whether any terrain-driven generator kind exists, so callers can skip the
    /// grid when nothing could change.
    pub fn has_site_sources(&self) -> bool {
        self.generators
            .values()
            .any(|g| matches!(g.free, Some(FreeModel::Flow { .. })))
    }

    /// Recompute the terrain-driven sources the events touch. Call after sync.
    pub fn refresh_site(
        &mut self,
        grid: &mut Grid,
        world: &dyn BlockAccess,
        events: &[WorldEvent],
    ) {
        let mut changes = Vec::new();
        for (&pos, terminal) in &self.at {
            let Terminal::Source(i, block) = *terminal else {
                continue;
            };
            let Some(g) = self.generators.get(&block) else {
                continue;
            };
            let near = |p: BlockPos| {
                (p.x - pos.x).abs() <= coord(REACH)
                    && (p.y - pos.y).abs() <= coord(REACH)
                    && (p.z - pos.z).abs() <= coord(REACH)
            };
            let touched = |e: &WorldEvent| match *e {
                WorldEvent::ChunkLoaded(c) => {
                    let here = pos.chunk();
                    (c.x - here.x).abs() <= 1
                        && (c.y - here.y).abs() <= 1
                        && (c.z - here.z).abs() <= 1
                }
                WorldEvent::BlockChanged { pos: p, .. } => near(p),
                WorldEvent::ChunkUnloaded(_) => false,
            };
            let out: Power = match g.free {
                Some(FreeModel::Flow { num, den }) if events.iter().any(touched) => {
                    let n = self.liquid_cells(world, pos);
                    g.max_output.min(n * u64::from(num) / u64::from(den.max(1)))
                }
                _ => continue,
            };
            changes.push((pos, i, out));
        }
        for (pos, i, out) in changes {
            let out = self.drive.note(pos, out);
            grid.set_free_output(i, out);
        }
    }

    fn liquid_cells(&self, world: &dyn BlockAccess, pos: BlockPos) -> u64 {
        let mut n = 0;
        for dx in -REACH..=REACH {
            for dy in -REACH..=REACH {
                for dz in -REACH..=REACH {
                    if (dx, dy, dz) == (0, 0, 0) {
                        continue;
                    }
                    let p = BlockPos::new(pos.x + coord(dx), pos.y + coord(dy), pos.z + coord(dz));
                    n += u64::from(world.block(p).is_some_and(|b| self.liquids.contains(&b)));
                }
            }
        }
        n
    }
}
