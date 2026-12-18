//! Voxel world adapter: conduit blocks become the routing topology.

use crate::route::Topology;
use crate::Cell;
use mw_world::{BlockAccess, BlockId, BlockPos};

/// Cells are connected when both hold a conduit block and touch by a face.
/// Unloaded chunks count as not connected.
pub struct WorldTopology<'a, W: BlockAccess> {
    pub world: &'a W,
    /// Block kinds that carry cargo (pipes, belts, endpoints).
    pub conduits: &'a [BlockId],
}

impl<W: BlockAccess> WorldTopology<'_, W> {
    pub fn is_conduit(&self, c: Cell) -> bool {
        self.world
            .block(BlockPos::new(c[0], c[1], c[2]))
            .is_some_and(|b| self.conduits.contains(&b))
    }
}

impl<W: BlockAccess> Topology for WorldTopology<'_, W> {
    fn neighbors(&self, cell: Cell, out: &mut Vec<Cell>) {
        for (axis, step) in [(0, 1), (0, -1), (1, 1), (1, -1), (2, 1), (2, -1)] {
            let mut n = cell;
            n[axis] += step;
            if self.is_conduit(n) {
                out.push(n);
            }
        }
    }
}
