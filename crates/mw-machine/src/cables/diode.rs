//! One-way valves: a block between two cables that lets power through in one direction only.
//! It is not a node. It links the first two cables touching it, in face order, and power
//! flows toward the positive side of the axis unless the valve was flipped by hand. The flip is kept
//! by position and survives a chunk unload.

use super::skeleton::{chunk_span, CableIndex};
use super::{CableKind, CableMap};
use mw_power::{Link, LinkKind};
use mw_world::{BlockId, BlockPos, Chunk, ChunkPos, Face};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Default)]
pub(super) struct Diodes {
    kinds: BTreeSet<BlockId>,
    at: BTreeSet<BlockPos>,
    flipped: BTreeSet<BlockPos>,
}

impl Diodes {
    pub(super) fn is_diode(&self, block: BlockId) -> bool {
        self.kinds.contains(&block)
    }

    pub(super) fn positions(&self) -> impl Iterator<Item = BlockPos> + '_ {
        self.at.iter().copied()
    }

    /// Move the hand-set flip from one position to another. Returns whether there was one.
    pub(super) fn carry(&mut self, from: BlockPos, to: Option<BlockPos>) -> bool {
        let flipped = self.flipped.remove(&from);
        self.flipped.extend(to.filter(|_| flipped));
        flipped
    }

    /// Track one block change. Returns whether a valve appeared or went away.
    pub(super) fn set(&mut self, pos: BlockPos, block: BlockId) -> bool {
        if self.kinds.contains(&block) {
            self.at.insert(pos)
        } else {
            self.flipped.remove(&pos);
            self.at.remove(&pos)
        }
    }

    /// Make the valves recorded in one loaded chunk match its blocks.
    pub(super) fn reconcile(&mut self, c: ChunkPos, chunk: &Chunk) -> bool {
        if self.kinds.is_empty() {
            return false;
        }
        let stale: Vec<BlockPos> = self
            .at
            .range(chunk_span(c))
            .chain(self.flipped.range(chunk_span(c)))
            .copied()
            .filter(|p| p.chunk() == c)
            .collect();
        let has = chunk.palette().iter().any(|b| self.kinds.contains(b));
        if !has && stale.is_empty() {
            return false;
        }
        let origin = c.origin();
        let found: BTreeSet<BlockPos> = chunk
            .iter()
            .filter(|(_, b)| has && self.kinds.contains(b))
            .map(|(l, _)| origin.offset([l.x.into(), l.y.into(), l.z.into()]))
            .collect();
        let stale: Vec<BlockPos> = stale.into_iter().filter(|p| !found.contains(p)).collect();
        let mut changed = !stale.is_empty();
        for p in stale {
            self.at.remove(&p);
            self.flipped.remove(&p);
        }
        for p in found {
            changed |= self.at.insert(p);
        }
        changed
    }

    /// One link per valve that touches two different cables.
    pub(super) fn links(
        &self,
        index: &CableIndex,
        wires: &BTreeMap<BlockPos, CableKind>,
    ) -> Vec<Link> {
        let mut out = Vec::new();
        for &pos in &self.at {
            let mut ends = Face::ALL.iter().filter_map(|&f| {
                let p = pos.neighbor(f);
                let capacity = wires.get(&p)?.capacity;
                Some((index.get(p)?, capacity))
            });
            let (Some(first), Some(second)) = (ends.next(), ends.next()) else {
                continue;
            };
            // Face order runs +x before -x, so by default power goes toward the positive side.
            let (from, to) = if self.flipped.contains(&pos) {
                (first, second)
            } else {
                (second, first)
            };
            out.push(Link {
                a: from.0,
                b: to.0,
                kind: LinkKind::Diode,
                capacity: from.1.min(to.1),
            });
        }
        out
    }
}

impl CableMap {
    /// Register a block as a one-way valve.
    pub fn register_diode(&mut self, block: BlockId) {
        self.layout = None;
        self.diodes.kinds.insert(block);
    }

    /// Whether a one-way valve stands at `pos`.
    pub fn is_diode_at(&self, pos: BlockPos) -> bool {
        self.diodes.at.contains(&pos)
    }

    /// Whether the valve at `pos` was flipped from its default direction.
    pub fn diode_flipped(&self, pos: BlockPos) -> bool {
        self.diodes.flipped.contains(&pos)
    }

    /// Flip the valve at `pos`; returns whether it is flipped now, `None` with no valve there.
    pub(crate) fn flip_diode(&mut self, pos: BlockPos) -> Option<bool> {
        if !self.diodes.at.contains(&pos) {
            return None;
        }
        self.layout = None;
        let flipped = !self.diodes.flipped.remove(&pos);
        if flipped {
            self.diodes.flipped.insert(pos);
        }
        Some(flipped)
    }

    /// Flipped valves in position order, for saving.
    pub fn flipped_diodes(&self) -> Vec<BlockPos> {
        self.diodes.flipped.iter().copied().collect()
    }

    pub(crate) fn restore_flipped_diode(&mut self, pos: BlockPos) {
        self.layout = None;
        self.diodes.flipped.insert(pos);
    }
}
