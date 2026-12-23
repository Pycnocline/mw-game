//! High-power busbars. A bus block is not a cable: it only joins other bus
//! blocks, and a terminal is the one way in or out of a grid segment. Pairs of
//! remote stations link two grid segments anywhere in the world. Every block
//! here stays resident while its chunk is unloaded, like cables do.

use super::bus_rules::broken_runs;
use super::skeleton::{chunk_span, CableIndex};
use mw_power::{rated_power, Link, LinkKind, Power, MAX_TIER};
use mw_world::{BlockId, BlockPos, Chunk, ChunkPos, Face};
use std::collections::BTreeMap;

/// The longest straight run of plain bus blocks between two relays.
pub const MAX_SPAN: usize = 64;

/// What a bus-family block does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BusBlock {
    /// A bus line block or relay tower. Only a relay may turn or branch.
    Line { capacity: Power, relay: bool },
    /// Joins a grid segment of `tier` to the bus. Limit is rated power times 4.
    Terminal { tier: u8 },
    /// One end of a remote link, joined to its partner by [`Bus::pair`].
    Remote,
    /// A charging port. Two ports face to face are joined like a remote link, but by the
    /// host that sees them meet, and without upkeep.
    Dock,
}

/// Capacity of a remote link in both directions, units per second.
pub const REMOTE_CAPACITY: Power = 10_000;

/// Capacity between two joined charging ports in both directions, units per second.
pub const DOCK_CAPACITY: Power = 2_000;

#[derive(Default)]
pub(super) struct Bus {
    kinds: BTreeMap<BlockId, BusBlock>,
    at: BTreeMap<BlockPos, BusBlock>,
    /// Symmetric: both ends are keys.
    pairs: BTreeMap<BlockPos, BlockPos>,
}

impl Bus {
    pub(super) fn register(&mut self, block: BlockId, kind: BusBlock) {
        self.kinds.insert(block, kind);
    }

    pub(super) fn is_bus(&self, block: BlockId) -> bool {
        self.kinds.contains_key(&block)
    }

    pub(super) fn positions(&self) -> impl Iterator<Item = BlockPos> + '_ {
        self.at.keys().copied()
    }

    pub(super) fn touches(&self, pos: BlockPos) -> bool {
        self.at.contains_key(&pos)
            || Face::ALL
                .iter()
                .any(|&f| self.at.contains_key(&pos.neighbor(f)))
    }

    fn lines(&self) -> BTreeMap<BlockPos, (Power, bool)> {
        self.at
            .iter()
            .filter_map(|(&p, &b)| match b {
                BusBlock::Line { capacity, relay } => Some((p, (capacity, relay))),
                _ => None,
            })
            .collect()
    }

    pub(super) fn set(&mut self, pos: BlockPos, block: BlockId) -> bool {
        match self.kinds.get(&block) {
            Some(&k) => {
                let changed = self.at.insert(pos, k) != Some(k);
                self.pairs_prune(pos);
                changed
            }
            None => {
                let removed = self.at.remove(&pos).is_some();
                self.pairs_prune(pos);
                removed
            }
        }
    }

    /// A pair only stands while both ends are remote stations or charging ports.
    fn pairs_prune(&mut self, pos: BlockPos) {
        if matches!(self.at.get(&pos), Some(BusBlock::Remote | BusBlock::Dock)) {
            return;
        }
        if let Some(other) = self.pairs.remove(&pos) {
            self.pairs.remove(&other);
        }
    }

    pub(super) fn reconcile(&mut self, c: ChunkPos, chunk: &Chunk) -> bool {
        let stale: Vec<BlockPos> = self
            .at
            .range(chunk_span(c))
            .map(|(&p, _)| p)
            .filter(|p| p.chunk() == c)
            .collect();
        let origin = c.origin();
        let mut found = BTreeMap::new();
        if chunk.palette().iter().any(|b| self.kinds.contains_key(b)) {
            for (local, block) in chunk.iter() {
                if let Some(&k) = self.kinds.get(&block) {
                    found.insert(
                        origin.offset([local.x.into(), local.y.into(), local.z.into()]),
                        k,
                    );
                }
            }
        }
        let mut changed = false;
        for p in stale {
            if !found.contains_key(&p) {
                self.at.remove(&p);
                self.pairs_prune(p);
                changed = true;
            }
        }
        for (p, k) in found {
            changed |= self.at.insert(p, k) != Some(k);
        }
        changed
    }

    /// Pair two remote stations. Each end may have only one partner.
    pub(super) fn pair(&mut self, a: BlockPos, b: BlockPos) -> Result<(), &'static str> {
        let remote = |p| self.at.get(&p) == Some(&BusBlock::Remote);
        if a == b || !remote(a) || !remote(b) {
            return Err("两端都必须是远程输电站");
        }
        self.unpair(a);
        self.unpair(b);
        self.pairs.insert(a, b);
        self.pairs.insert(b, a);
        Ok(())
    }

    /// Keep a saved pair before its blocks have streamed in. It carries
    /// energy once both ends exist.
    pub(super) fn restore(&mut self, a: BlockPos, b: BlockPos) {
        if a != b {
            self.unpair(a);
            self.unpair(b);
            self.pairs.insert(a, b);
            self.pairs.insert(b, a);
        }
    }

    pub(super) fn unpair(&mut self, a: BlockPos) -> bool {
        let Some(b) = self.pairs.remove(&a) else {
            return false;
        };
        self.pairs.remove(&b);
        true
    }

    pub(super) fn pairs(&self) -> impl Iterator<Item = (BlockPos, BlockPos)> + '_ {
        self.pairs
            .iter()
            .filter(|(a, b)| a < b)
            .map(|(&a, &b)| (a, b))
    }

    pub(super) fn is_remote(&self, pos: BlockPos) -> bool {
        self.at.get(&pos) == Some(&BusBlock::Remote)
    }

    pub(super) fn is_dock(&self, pos: BlockPos) -> bool {
        self.at.get(&pos) == Some(&BusBlock::Dock)
    }

    pub(super) fn is_dock_block(&self, block: BlockId) -> bool {
        self.kinds.get(&block) == Some(&BusBlock::Dock)
    }

    pub(super) fn partner(&self, a: BlockPos) -> Option<BlockPos> {
        self.pairs.get(&a).copied()
    }

    /// Bus line nodes in position order, starting at `first`.
    pub(super) fn nodes(&self, first: usize) -> BTreeMap<BlockPos, usize> {
        self.lines()
            .keys()
            .enumerate()
            .map(|(i, &p)| (p, first + i))
            .collect()
    }

    /// Links between bus lines, terminals into the grid, and remote pairs.
    /// `cables` gives the grid node of a cable block, `bus` the node of a bus
    /// line. Returns the links and the grid node each paired station uses.
    pub(super) fn links(
        &self,
        cables: &CableIndex,
        bus: &BTreeMap<BlockPos, usize>,
        attach: &BTreeMap<BlockPos, usize>,
    ) -> (Vec<Link>, BTreeMap<BlockPos, usize>) {
        let lines = self.lines();
        let mut links = Vec::new();
        let broken = broken_runs(&lines);
        for (&pos, &(cap, _)) in &lines {
            for face in [Face::PosX, Face::PosY, Face::PosZ] {
                let q = pos.neighbor(face);
                let Some(&(other, _)) = lines.get(&q) else {
                    continue;
                };
                if broken.contains(&pos) || broken.contains(&q) {
                    continue;
                }
                links.push(Link {
                    a: bus[&pos],
                    b: bus[&q],
                    kind: LinkKind::Cable {
                        rated_tier: MAX_TIER,
                    },
                    capacity: cap.min(other),
                });
            }
        }
        // A cable first; otherwise the node of a machine or generator beside it.
        let grid_side = |pos: BlockPos| {
            Face::ALL
                .iter()
                .find_map(|&f| cables.get(pos.neighbor(f)))
                .or_else(|| {
                    Face::ALL
                        .iter()
                        .find_map(|&f| attach.get(&pos.neighbor(f)).copied())
                })
        };
        let mut stations = BTreeMap::new();
        for (&pos, &kind) in &self.at {
            match kind {
                BusBlock::Terminal { tier } => {
                    let Some(a) = grid_side(pos) else { continue };
                    let Some(&b) = Face::ALL.iter().find_map(|&f| bus.get(&pos.neighbor(f))) else {
                        continue;
                    };
                    links.push(Link {
                        a,
                        b,
                        kind: LinkKind::Terminal { tier },
                        capacity: rated_power(tier) * 4,
                    });
                }
                BusBlock::Remote | BusBlock::Dock => {
                    if let (Some(node), Some(_)) = (grid_side(pos), self.pairs.get(&pos)) {
                        stations.insert(pos, node);
                    }
                }
                BusBlock::Line { .. } => {}
            }
        }
        let mut live = BTreeMap::new();
        for (a, b) in self.pairs() {
            if let (Some(&na), Some(&nb)) = (stations.get(&a), stations.get(&b)) {
                let docks = self.is_dock(a) && self.is_dock(b);
                if !docks {
                    live.insert(a, na);
                    live.insert(b, nb);
                }
                links.push(Link {
                    a: na,
                    b: nb,
                    kind: LinkKind::Remote,
                    capacity: if docks {
                        DOCK_CAPACITY
                    } else {
                        REMOTE_CAPACITY
                    },
                });
            }
        }
        (links, live)
    }
}
