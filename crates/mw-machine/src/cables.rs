//! Cable blocks to grid nodes. Each cable block is one node; touching cables are
//! linked; a machine touches the cable on its first connected face.

use mw_power::{Link, LinkKind, Power};
use mw_world::{BlockAccess, BlockId, BlockPos, Face, World, WorldEvent, CHUNK_SIZE};
use std::collections::BTreeMap;

mod extra;
mod local;

/// What a cable block carries. A link between two cables takes the weaker values.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CableKind {
    pub rated_tier: u8,
    pub capacity: Power,
}

/// Node and link set derived from the cables, plus where each terminal attaches.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Network {
    pub nodes: usize,
    pub links: Vec<Link>,
    pub attach: BTreeMap<BlockPos, usize>,
}

#[derive(Default)]
pub struct CableMap {
    kinds: BTreeMap<BlockId, CableKind>,
    cables: BTreeMap<BlockPos, CableKind>,
    layout: Option<local::Layout>,
    /// 宿主登记的额外接线端子（如温控炉）及其当前节点。
    extra: BTreeMap<BlockPos, usize>,
}

/// Capacity of a single cable per tier, in units/s. Tiers 1, 2, 3 and 5 follow the
/// transmission design table; the others are interpolated on the same curve.
pub const TIER_CAPACITY: [Power; 8] = [20, 60, 240, 900, 3_000, 9_000, 27_000, 81_000];

impl CableMap {
    /// Registers `base:cable` (tier 0) and `base:cable_t0` to `base:cable_t7` for
    /// every name the registry knows. Returns how many blocks were registered.
    pub fn register_tiers(&mut self, reg: &dyn mw_world::BlockRegistry) -> usize {
        let mut n = 0;
        let names = std::iter::once(("base:cable".to_string(), 0u8))
            .chain((0..=7u8).map(|t| (format!("base:cable_t{t}"), t)));
        for (name, tier) in names {
            if let Some(id) = reg.lookup(&name) {
                let capacity = TIER_CAPACITY[usize::from(tier)];
                self.register(
                    id,
                    CableKind {
                        rated_tier: tier,
                        capacity,
                    },
                );
                n += 1;
            }
        }
        n
    }

    pub fn register(&mut self, block: BlockId, kind: CableKind) {
        self.layout = None;
        self.kinds.insert(block, kind);
    }

    pub fn is_cable(&self, block: BlockId) -> bool {
        self.kinds.contains_key(&block)
    }

    pub fn len(&self) -> usize {
        self.cables.len()
    }

    pub fn is_empty(&self) -> bool {
        self.cables.is_empty()
    }

    /// Follow world events in order. A loaded chunk is scanned once, a changed
    /// block updates one entry, an unloaded chunk drops its cables.
    pub fn apply(&mut self, world: &World, events: &[WorldEvent]) -> bool {
        self.layout = None;
        let mut changed = false;
        for event in events {
            match *event {
                WorldEvent::BlockChanged { pos, new, .. } => {
                    changed |= match self.kinds.get(&new) {
                        Some(k) => self.cables.insert(pos, *k) != Some(*k),
                        None => self.cables.remove(&pos).is_some(),
                    };
                }
                WorldEvent::ChunkLoaded(c) => {
                    let o = c.origin();
                    let all = (0..CHUNK_SIZE).flat_map(|x| {
                        (0..CHUNK_SIZE).flat_map(move |y| (0..CHUNK_SIZE).map(move |z| (x, y, z)))
                    });
                    for pos in all.map(|(x, y, z)| o.offset([x, y, z])) {
                        if let Some(k) = world.block(pos).and_then(|b| self.kinds.get(&b)) {
                            self.cables.insert(pos, *k);
                            changed = true;
                        }
                    }
                }
                WorldEvent::ChunkUnloaded(c) => {
                    let gone: Vec<_> = self
                        .cables
                        .keys()
                        .copied()
                        .filter(|p| p.chunk() == c)
                        .collect();
                    changed |= !gone.is_empty();
                    gone.iter().for_each(|p| {
                        self.cables.remove(p);
                    });
                }
            }
        }
        changed
    }

    /// Nodes follow cable position order, so every run builds the same network.
    /// Terminals with no cable on any face get a node of their own.
    pub fn network(&self, terminals: &[BlockPos]) -> Network {
        self.indexed_network(terminals).0
    }

    fn indexed_network(&self, terminals: &[BlockPos]) -> (Network, BTreeMap<BlockPos, usize>) {
        let index: BTreeMap<BlockPos, usize> = self
            .cables
            .keys()
            .enumerate()
            .map(|(i, &p)| (p, i))
            .collect();
        let mut links = Vec::new();
        for (&pos, kind) in &self.cables {
            for face in [Face::PosX, Face::PosY, Face::PosZ] {
                let Some(other) = self.cables.get(&pos.neighbor(face)) else {
                    continue;
                };
                links.push(Link {
                    a: index[&pos],
                    b: index[&pos.neighbor(face)],
                    kind: LinkKind::Cable {
                        rated_tier: kind.rated_tier.min(other.rated_tier),
                    },
                    capacity: kind.capacity.min(other.capacity),
                });
            }
        }
        let mut nodes = index.len();
        let mut attach = BTreeMap::new();
        let mut sorted = terminals.to_vec();
        sorted.sort();
        for pos in sorted {
            let found = Face::ALL.iter().find_map(|&f| index.get(&pos.neighbor(f)));
            attach.insert(
                pos,
                found.copied().unwrap_or_else(|| {
                    nodes += 1;
                    nodes - 1
                }),
            );
        }
        (
            Network {
                nodes,
                links,
                attach,
            },
            index,
        )
    }
}
