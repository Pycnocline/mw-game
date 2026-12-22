//! In-line grid meters: an ordinary cable block whose position is remembered, so the
//! host can read how much power passes through it.

use super::CableMap;
use crate::Factory;
use mw_world::{BlockId, BlockPos, Chunk, ChunkPos};
use std::collections::BTreeSet;

#[derive(Default)]
pub(super) struct Meters {
    kinds: BTreeSet<BlockId>,
    at: BTreeSet<BlockPos>,
}

impl Meters {
    /// Track one block change. The cable map handles the wiring itself.
    pub(super) fn set(&mut self, pos: BlockPos, block: BlockId) {
        if self.kinds.contains(&block) {
            self.at.insert(pos);
        } else {
            self.at.remove(&pos);
        }
    }

    /// Make the meters recorded in one loaded chunk match its blocks.
    pub(super) fn reconcile(&mut self, c: ChunkPos, chunk: &Chunk) {
        if self.kinds.is_empty() {
            return;
        }
        self.at.retain(|p| p.chunk() != c);
        // Almost no chunk holds a meter, so ask the palette before walking every cell.
        if !chunk.palette().iter().any(|b| self.kinds.contains(b)) {
            return;
        }
        let origin = c.origin();
        self.at.extend(
            chunk
                .iter()
                .filter(|(_, b)| self.kinds.contains(b))
                .map(|(l, _)| origin.offset([l.x.into(), l.y.into(), l.z.into()])),
        );
    }
}

impl CableMap {
    /// Register a block as a grid meter. It must also be registered as a cable.
    pub fn register_meter(&mut self, block: BlockId) {
        self.meters.kinds.insert(block);
    }

    /// Whether a grid meter stands at `pos`.
    pub fn is_meter_at(&self, pos: BlockPos) -> bool {
        self.meters.at.contains(&pos)
    }

    /// Positions of the grid meters currently known, in a stable order.
    pub fn meter_positions(&self) -> impl Iterator<Item = BlockPos> + '_ {
        self.meters.at.iter().copied()
    }
}

impl Factory {
    /// Power passing through the meter at `pos` in the latest settlement, in units per
    /// second: the busiest of the links touching it. `None` without a meter there.
    pub fn meter_power(&self, pos: BlockPos) -> Option<u64> {
        if !self.cables.is_meter_at(pos) {
            return None;
        }
        let Some(node) = self.cable_node(pos) else {
            return Some(0);
        };
        let used = &self.plant.flows().link_used;
        let links = &self.plant.grid().spec().links;
        Some(
            links
                .iter()
                .zip(used)
                .filter(|(l, _)| l.a == node || l.b == node)
                .map(|(_, &u)| u)
                .max()
                .unwrap_or(0),
        )
    }
}
