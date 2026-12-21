//! Transformer blocks: one block between two cable groups of adjacent tiers. It
//! is not a node. It links the cable touching it at the high tier to the cable
//! touching it at the tier below, so a high tier source can feed low tier loads.

use super::skeleton::{chunk_span, CableIndex};
use super::CableKind;
use mw_power::{rated_power, Link, LinkKind};
use mw_world::{BlockId, BlockPos, Chunk, ChunkPos, Face};
use std::collections::BTreeMap;

#[derive(Default)]
pub(super) struct Transformers {
    kinds: BTreeMap<BlockId, u8>,
    at: BTreeMap<BlockPos, u8>,
}

impl Transformers {
    pub(super) fn register(&mut self, block: BlockId, high_tier: u8) {
        self.kinds.insert(block, high_tier);
    }

    pub(super) fn is_transformer(&self, block: BlockId) -> bool {
        self.kinds.contains_key(&block)
    }

    pub(super) fn positions(&self) -> impl Iterator<Item = BlockPos> + '_ {
        self.at.keys().copied()
    }

    pub(super) fn set(&mut self, pos: BlockPos, block: BlockId) -> bool {
        match self.kinds.get(&block) {
            Some(&tier) => self.at.insert(pos, tier) != Some(tier),
            None => self.at.remove(&pos).is_some(),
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
                if let Some(&tier) = self.kinds.get(&block) {
                    let at = origin.offset([local.x.into(), local.y.into(), local.z.into()]);
                    found.insert(at, tier);
                }
            }
        }
        let mut changed = false;
        for p in stale {
            if !found.contains_key(&p) {
                self.at.remove(&p);
                changed = true;
            }
        }
        for (p, tier) in found {
            changed |= self.at.insert(p, tier) != Some(tier);
        }
        changed
    }

    /// One link per transformer that touches both a cable of its high tier and a
    /// cable of the tier below. The first matching face in `Face::ALL` order wins.
    pub(super) fn links(
        &self,
        index: &CableIndex,
        wires: &BTreeMap<BlockPos, CableKind>,
    ) -> Vec<Link> {
        let mut out = Vec::new();
        for (&pos, &high) in &self.at {
            let side = |tier: u8| {
                Face::ALL.iter().find_map(|&f| {
                    let p = pos.neighbor(f);
                    (wires.get(&p)?.rated_tier == tier).then(|| index.get(p))?
                })
            };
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
