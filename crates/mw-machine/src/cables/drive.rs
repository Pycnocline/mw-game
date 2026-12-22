//! Direct drive: a water wheel or wind hub with no cable runs one machine that
//! touches it, by sharing that machine's grid node. While the wheel turns at all
//! it gives that machine enough power (mechanical drive only knows turning or
//! not); see [`crate::PowerBlocks`].

use super::skeleton::chunk_span;
use super::CableMap;
use crate::bodies::Bodies;
use mw_world::{BlockId, BlockPos, Chunk, ChunkPos, Face};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Default)]
pub(super) struct Drives {
    kinds: BTreeSet<BlockId>,
    at: BTreeSet<BlockPos>,
}

impl Drives {
    /// Track one block change. Returns whether a drive appeared or went away.
    pub(super) fn set(&mut self, pos: BlockPos, block: BlockId) -> bool {
        if self.kinds.contains(&block) {
            self.at.insert(pos)
        } else {
            self.at.remove(&pos)
        }
    }

    /// Make the drives recorded in one loaded chunk match its blocks.
    pub(super) fn reconcile(&mut self, c: ChunkPos, chunk: &Chunk) -> bool {
        if self.kinds.is_empty() {
            return false;
        }
        let stale: Vec<BlockPos> = self
            .at
            .range(chunk_span(c))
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
        let mut changed = false;
        for p in stale.into_iter().filter(|p| !found.contains(p)) {
            changed |= self.at.remove(&p);
        }
        for p in found {
            changed |= self.at.insert(p);
        }
        changed
    }

    /// Join each drive that found no cable to the first neighbouring terminal
    /// that found none either. `loose` are the terminals without a cable.
    pub(super) fn couple(
        &self,
        loose: &BTreeSet<BlockPos>,
        bodies: &Bodies,
        attach: &mut BTreeMap<BlockPos, usize>,
    ) -> BTreeSet<BlockPos> {
        let mut driven = BTreeSet::new();
        let mut taken = BTreeSet::new();
        for drive in self.at.iter().filter(|p| loose.contains(p)) {
            let next = Face::ALL
                .into_iter()
                .map(|f| drive.neighbor(f))
                .map(|n| bodies.home(n).unwrap_or(n))
                .find(|n| loose.contains(n) && !self.at.contains(n) && !taken.contains(n));
            if let (Some(machine), Some(&node)) = (next, attach.get(drive)) {
                attach.insert(machine, node);
                taken.insert(machine);
                driven.insert(*drive);
            }
        }
        driven
    }
}

impl CableMap {
    /// Register a source that drives one touching machine without a cable.
    pub fn register_direct_drive(&mut self, block: BlockId) {
        self.layout = None;
        self.drives.kinds.insert(block);
    }
}
