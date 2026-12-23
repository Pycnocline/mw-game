//! Transformer blocks: one block between two cable groups of adjacent tiers. It
//! is not a node. It links the cable touching it at the high tier to the cable
//! touching it at the tier below, so a high tier source can feed low tier loads.
//! One that fills several cells may be touched on any of them. A held one links nothing.

use super::skeleton::{chunk_span, CableIndex};
use super::CableKind;
use mw_power::{rated_power, Link, LinkKind};
use mw_world::{body::Cell, BlockId, BlockPos, Chunk, ChunkPos, Face};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

/// Its higher tier and the cells it fills besides its own.
#[derive(Clone, Debug, PartialEq)]
struct Kind {
    high: u8,
    cells: Arc<[Cell]>,
}

impl Kind {
    /// Cables of `tier` against any of its cells.
    fn touching<'a>(
        &'a self,
        pos: BlockPos,
        tier: u8,
        wires: &'a BTreeMap<BlockPos, CableKind>,
    ) -> impl Iterator<Item = BlockPos> + 'a {
        let cells = std::iter::once(pos).chain(self.cells.iter().map(move |c| pos.offset(c.at)));
        cells
            .flat_map(|c| Face::ALL.map(|f| c.neighbor(f)))
            .filter(move |p| wires.get(p).is_some_and(|w| w.rated_tier == tier))
    }
}

#[derive(Default)]
pub(super) struct Transformers {
    kinds: BTreeMap<BlockId, Kind>,
    at: BTreeMap<BlockPos, Kind>,
    /// Told to stay open; kept while its chunk is away.
    held: BTreeSet<BlockPos>,
}

impl Transformers {
    pub(super) fn register(&mut self, block: BlockId, high_tier: u8) {
        let cells = Arc::from([]);
        let high = high_tier;
        self.kinds.insert(block, Kind { high, cells });
    }

    /// `block` is `base` turned another way, filling `cells`.
    pub(super) fn note_body(&mut self, base: BlockId, block: BlockId, cells: &Arc<[Cell]>) {
        if let Some(high) = self.kinds.get(&base).map(|k| k.high) {
            let cells = cells.clone();
            self.kinds.insert(block, Kind { high, cells });
        }
    }

    /// Whether one has its own cell at `pos`.
    pub(super) fn stands_at(&self, pos: BlockPos) -> bool {
        self.at.contains_key(&pos)
    }

    /// Hold the one at `pos` open or let it work. Returns whether that changed.
    pub(super) fn hold(&mut self, pos: BlockPos, held: bool) -> bool {
        match held {
            true => self.held.insert(pos),
            false => self.held.remove(&pos),
        }
    }

    pub(super) fn is_joined(&self, pos: BlockPos, wires: &BTreeMap<BlockPos, CableKind>) -> bool {
        let working = self.at.get(&pos).filter(|_| !self.held.contains(&pos));
        working.is_some_and(|kind| {
            [kind.high, kind.high.saturating_sub(1)]
                .iter()
                .all(|&t| kind.touching(pos, t, wires).next().is_some())
        })
    }

    pub(super) fn is_transformer(&self, block: BlockId) -> bool {
        self.kinds.contains_key(&block)
    }

    pub(super) fn positions(&self) -> impl Iterator<Item = BlockPos> + '_ {
        self.at.keys().copied()
    }

    pub(super) fn set(&mut self, pos: BlockPos, block: BlockId) -> bool {
        match self.kinds.get(&block) {
            Some(kind) => self.at.insert(pos, kind.clone()).as_ref() != Some(kind),
            None => {
                self.held.remove(&pos);
                self.at.remove(&pos).is_some()
            }
        }
    }

    /// Make the transformers recorded in one loaded chunk match its blocks.
    pub(super) fn reconcile(&mut self, c: ChunkPos, chunk: &Chunk) -> bool {
        let has = chunk.palette().iter().any(|b| self.kinds.contains_key(b));
        let stale: Vec<BlockPos> = self
            .at
            .range(chunk_span(c))
            .map(|(&p, _)| p)
            .filter(|p| p.chunk() == c)
            .collect();
        if !has && stale.is_empty() {
            return false;
        }
        let origin = c.origin();
        let mut found = BTreeMap::new();
        if has {
            for (local, block) in chunk.iter() {
                if let Some(kind) = self.kinds.get(&block) {
                    let at = origin.offset([local.x.into(), local.y.into(), local.z.into()]);
                    found.insert(at, kind.clone());
                }
            }
        }
        let mut changed = false;
        for p in stale {
            if !found.contains_key(&p) {
                self.at.remove(&p);
                self.held.remove(&p);
                changed = true;
            }
        }
        for (p, kind) in found {
            changed |= self.at.insert(p, kind.clone()) != Some(kind);
        }
        changed
    }

    /// One link per transformer that touches both a cable of its high tier and a
    /// cable of the tier below. The first match wins: its own cell first, then the
    /// others in body order, each in `Face::ALL` order.
    pub(super) fn links(
        &self,
        index: &CableIndex,
        wires: &BTreeMap<BlockPos, CableKind>,
    ) -> Vec<Link> {
        let mut out = Vec::new();
        for (&pos, kind) in self.at.iter().filter(|(p, _)| !self.held.contains(p)) {
            let high = kind.high;
            let side = |tier: u8| kind.touching(pos, tier, wires).find_map(|p| index.get(p));
            if let (Some(a), Some(b)) = (side(high), side(high.saturating_sub(1))) {
                if a != b {
                    out.push(Link {
                        a,
                        b,
                        kind: LinkKind::Transformer { high_tier: high },
                        capacity: rated_power(high),
                    });
                }
            }
        }
        out
    }
}
