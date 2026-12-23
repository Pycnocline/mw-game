//! Line switches: an ordinary cable block that can be opened. An open switch keeps its
//! node but has no links, so the grid splits there; closing it joins the two sides again.
//! The open state is kept by position and survives a chunk unload.

use super::skeleton::chunk_span;
use super::CableMap;
use mw_world::{BlockId, BlockPos, Chunk, ChunkPos};
use std::collections::BTreeSet;

#[derive(Default)]
pub(super) struct Switches {
    kinds: BTreeSet<BlockId>,
    at: BTreeSet<BlockPos>,
    open: BTreeSet<BlockPos>,
}

impl Switches {
    pub(super) fn is_open(&self, pos: BlockPos) -> bool {
        self.open.contains(&pos)
    }

    /// Move the hand-set state from one position to another. Returns whether there was any.
    pub(super) fn carry(&mut self, from: BlockPos, to: Option<BlockPos>) -> bool {
        let open = self.open.remove(&from);
        self.open.extend(to.filter(|_| open));
        open
    }

    pub(super) fn any_open(&self) -> bool {
        !self.open.is_empty()
    }

    /// Track one block change. Returns whether a switch appeared or went away.
    pub(super) fn set(&mut self, pos: BlockPos, block: BlockId) -> bool {
        if self.kinds.contains(&block) {
            self.at.insert(pos)
        } else {
            self.open.remove(&pos);
            self.at.remove(&pos)
        }
    }

    /// Make the switches recorded in one loaded chunk match its blocks.
    pub(super) fn reconcile(&mut self, c: ChunkPos, chunk: &Chunk) -> bool {
        if self.kinds.is_empty() {
            return false;
        }
        let stale: Vec<BlockPos> = self
            .at
            .range(chunk_span(c))
            .chain(self.open.range(chunk_span(c)))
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
            self.open.remove(&p);
        }
        for p in found {
            changed |= self.at.insert(p);
        }
        changed
    }
}

impl CableMap {
    /// Register a block as a line switch. It must also be registered as a cable.
    pub fn register_switch(&mut self, block: BlockId) {
        self.layout = None;
        self.switches.kinds.insert(block);
    }

    /// Whether a line switch stands at `pos`.
    pub fn is_switch_at(&self, pos: BlockPos) -> bool {
        self.switches.at.contains(&pos)
    }

    /// Whether the switch at `pos` is open.
    pub fn switch_open(&self, pos: BlockPos) -> bool {
        self.switches.is_open(pos)
    }

    /// Flip the switch at `pos`; returns whether it is open now, `None` with no switch there.
    pub(crate) fn toggle_switch(&mut self, pos: BlockPos) -> Option<bool> {
        if !self.switches.at.contains(&pos) {
            return None;
        }
        self.layout = None;
        let open = !self.switches.open.remove(&pos);
        if open {
            self.switches.open.insert(pos);
        }
        Some(open)
    }

    /// The hand-set state of a switch or valve moves with its block to `to`.
    pub(crate) fn move_settings(&mut self, from: BlockPos, to: BlockPos) {
        let moved = self.switches.carry(from, Some(to)) | self.diodes.carry(from, Some(to));
        if moved {
            self.layout = None;
        }
    }

    /// Positions with a hand-set state.
    pub(crate) fn settings(&self) -> impl Iterator<Item = BlockPos> + '_ {
        self.open_switches()
            .into_iter()
            .chain(self.flipped_diodes())
    }

    pub(crate) fn has_settings(&self, pos: BlockPos) -> bool {
        self.switch_open(pos) || self.diode_flipped(pos)
    }

    pub(crate) fn forget_settings(&mut self, pos: BlockPos) {
        if self.switches.carry(pos, None) | self.diodes.carry(pos, None) {
            self.layout = None;
        }
    }

    /// Open switches in position order, for saving.
    pub fn open_switches(&self) -> Vec<BlockPos> {
        self.switches.open.iter().copied().collect()
    }

    pub(crate) fn restore_open_switch(&mut self, pos: BlockPos) {
        self.layout = None;
        self.switches.open.insert(pos);
    }
}
