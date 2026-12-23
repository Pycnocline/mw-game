//! Mechanical drive: a water wheel or wind hub with no cable runs one machine,
//! either touching it or at the far end of drive shafts and gearboxes, by sharing
//! that machine's grid node. While the wheel turns at all it gives that machine
//! enough power (mechanical drive only knows turning or not); see
//! [`crate::PowerBlocks`]. A shaft passes rotation straight on; only a gearbox
//! turns it.

use super::skeleton::chunk_span;
use super::CableMap;
use crate::bodies::Bodies;
use mw_world::{BlockId, BlockPos, Chunk, ChunkPos, Face};
use std::collections::{BTreeMap, BTreeSet};

/// How many shaft and gearbox cells one source can turn through (provisional).
pub(super) const SHAFT_REACH: u32 = 16;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Part {
    Source,
    Shaft,
    Gearbox,
}

#[derive(Default)]
pub(super) struct Drives {
    kinds: BTreeMap<BlockId, Part>,
    at: BTreeMap<BlockPos, Part>,
}

impl Drives {
    /// Track one block change. Returns whether a drive part appeared or went away.
    pub(super) fn set(&mut self, pos: BlockPos, block: BlockId) -> bool {
        match self.kinds.get(&block) {
            Some(&part) => self.at.insert(pos, part) != Some(part),
            None => self.at.remove(&pos).is_some(),
        }
    }

    /// Make the parts recorded in one loaded chunk match its blocks.
    pub(super) fn reconcile(&mut self, c: ChunkPos, chunk: &Chunk) -> bool {
        if self.kinds.is_empty() {
            return false;
        }
        let stale: Vec<BlockPos> = self
            .at
            .range(chunk_span(c))
            .map(|(&p, _)| p)
            .filter(|p| p.chunk() == c)
            .collect();
        let has = chunk.palette().iter().any(|b| self.kinds.contains_key(b));
        if !has && stale.is_empty() {
            return false;
        }
        let origin = c.origin();
        let found: BTreeMap<BlockPos, Part> = chunk
            .iter()
            .filter(|_| has)
            .filter_map(|(l, b)| {
                let pos = origin.offset([l.x.into(), l.y.into(), l.z.into()]);
                self.kinds.get(&b).map(|&part| (pos, part))
            })
            .collect();
        let mut changed = false;
        for p in stale.into_iter().filter(|p| !found.contains_key(p)) {
            changed |= self.at.remove(&p).is_some();
        }
        for (p, part) in found {
            changed |= self.at.insert(p, part) != Some(part);
        }
        changed
    }

    /// Join each source that found no cable to the nearest terminal it can turn
    /// that found none either. `loose` are the terminals without a cable. A source
    /// left without a machine helps turn one that already has a drive, so a
    /// stopped wheel never keeps a turning one off the machine between them.
    pub(super) fn couple(
        &self,
        loose: &BTreeSet<BlockPos>,
        bodies: &Bodies,
        attach: &mut BTreeMap<BlockPos, usize>,
    ) -> BTreeSet<BlockPos> {
        let mut driven = BTreeSet::new();
        let mut taken = BTreeSet::new();
        let mut spare = Vec::new();
        let sources = self.at.iter().filter(|(_, &p)| p == Part::Source);
        for drive in sources.map(|(p, _)| p).filter(|p| loose.contains(p)) {
            // Any cell of a machine that takes several leads to its main cell; a tall
            // wind hub touches cells of its own.
            let next = self.reach(*drive, |n| {
                let n = bodies.home(n).unwrap_or(n);
                (n != *drive && loose.contains(&n) && !taken.contains(&n)).then_some(n)
            });
            if let (Some(machine), Some(&node)) = (next, attach.get(drive)) {
                attach.insert(machine, node);
                taken.insert(machine);
                driven.insert(*drive);
            } else {
                spare.push(*drive);
            }
        }
        for drive in spare {
            let next = self.reach(drive, |n| {
                let n = bodies.home(n).unwrap_or(n);
                taken.contains(&n).then_some(n)
            });
            if let Some(&node) = next.and_then(|m| attach.get(&m)) {
                attach.insert(drive, node);
                driven.insert(drive);
            }
        }
        driven
    }

    /// Every cell outside the drive that rotation from a turning source gets to.
    pub(super) fn turned(&self, turning: impl Fn(BlockPos) -> bool) -> BTreeSet<BlockPos> {
        let mut out = BTreeSet::new();
        let sources = self.at.iter().filter(|(_, &p)| p == Part::Source);
        for source in sources.map(|(p, _)| *p).filter(|&p| turning(p)) {
            // Returning `None` keeps the search going past every cell it finds.
            let cells = std::cell::RefCell::new(&mut out);
            self.reach(source, |n| {
                cells.borrow_mut().insert(n);
                None
            });
        }
        out
    }

    /// The first free terminal, by distance and then face order, that rotation
    /// from `source` gets to.
    fn reach(
        &self,
        source: BlockPos,
        free: impl Fn(BlockPos) -> Option<BlockPos>,
    ) -> Option<BlockPos> {
        // A cell and the one way it may pass rotation on; a gearbox has no way set.
        let mut frontier: Vec<(BlockPos, Option<Face>)> = vec![(source, None)];
        let mut seen = BTreeSet::from([source]);
        for _ in 0..=SHAFT_REACH {
            let mut next = Vec::new();
            for (pos, way) in frontier {
                for face in Face::ALL
                    .into_iter()
                    .filter(|&f| way.is_none_or(|w| w == f))
                {
                    let n = pos.neighbor(face);
                    match self.at.get(&n) {
                        Some(Part::Source) => {}
                        Some(Part::Gearbox) if seen.insert(n) => next.push((n, None)),
                        // Crossing shafts stay separate, so shafts are not marked seen.
                        Some(Part::Shaft) => next.push((n, Some(face))),
                        Some(Part::Gearbox) => {}
                        None => {
                            if let Some(terminal) = free(n) {
                                return Some(terminal);
                            }
                        }
                    }
                }
            }
            frontier = next;
        }
        None
    }
}

impl CableMap {
    /// Cells that rotation reaches from the sources `turning` accepts: the ones
    /// a gearbox or source touches, and the ones a shaft points at.
    pub fn turned_cells(&self, turning: impl Fn(BlockPos) -> bool) -> BTreeSet<BlockPos> {
        self.drives.turned(turning)
    }

    /// Whether a water wheel or wind hub touches `pos`.
    pub fn touches_source(&self, pos: BlockPos) -> bool {
        let part = |f: Face| self.drives.at.get(&pos.neighbor(f));
        Face::ALL
            .into_iter()
            .any(|f| part(f) == Some(&Part::Source))
    }

    /// Whether `block` turns, passes on or turns rotation.
    pub fn is_drive_part(&self, block: BlockId) -> bool {
        self.drives.kinds.contains_key(&block)
    }

    /// Register a source that drives one touching machine without a cable.
    pub fn register_direct_drive(&mut self, block: BlockId) {
        self.layout = None;
        self.drives.kinds.insert(block, Part::Source);
    }

    /// Let `variant` (another look or facing of `base`) be the same drive part.
    pub(crate) fn alias_drive(&mut self, base: BlockId, variant: BlockId) {
        if let Some(&part) = self.drives.kinds.get(&base) {
            self.layout = None;
            self.drives.kinds.insert(variant, part);
        }
    }

    /// Register a drive shaft, which carries rotation straight on.
    pub fn register_drive_shaft(&mut self, block: BlockId) {
        self.layout = None;
        self.drives.kinds.insert(block, Part::Shaft);
    }

    /// Register a gearbox, which carries rotation any way.
    pub fn register_gearbox(&mut self, block: BlockId) {
        self.layout = None;
        self.drives.kinds.insert(block, Part::Gearbox);
    }
}
