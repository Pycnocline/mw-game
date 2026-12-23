//! Cable blocks to grid nodes. Each cable block is one node; touching cables are
//! linked; a machine touches the cable on its first connected face.

use crate::bodies::Bodies;
use mw_power::{Link, Power};
use mw_world::{BlockId, BlockPos, Chunk, ChunkPos, World, WorldEvent};
use std::collections::BTreeMap;

mod bus;
mod bus_api;
mod bus_rules;
mod diode;
mod drive;
mod extra;
mod health;
mod local;
mod meter;
mod skeleton;
mod switch;
mod transformer;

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
    /// Sources with no cable that drive a touching machine directly.
    pub driven: std::collections::BTreeSet<BlockPos>,
}

pub use bus::{BusBlock, DOCK_CAPACITY, MAX_SPAN, REMOTE_CAPACITY};
pub use bus_rules::REMOTE_UPKEEP;
pub use health::GridHealth;

#[derive(Default)]
pub struct CableMap {
    kinds: BTreeMap<BlockId, CableKind>,
    wires: Wires,
    /// 上次接线时的电缆与链路，改动几格时只重算那几格。
    kept: Option<skeleton::Kept>,
    transformers: transformer::Transformers,
    switches: switch::Switches,
    drives: drive::Drives,
    diodes: diode::Diodes,
    meters: meter::Meters,
    bus: bus::Bus,
    /// Grid nodes of paired remote stations, shared with the upkeep client.
    pub(crate) upkeep: bus_rules::Upkeep,
    layout: Option<local::Layout>,
    /// 宿主登记的额外接线端子（如温控炉）及其当前节点。
    extra: BTreeMap<BlockPos, usize>,
}

/// Keep global position order for deterministic node IDs. Per-chunk counts let
/// ordinary terrain loads skip the voxel scan and unchanged loads skip deletion.
#[derive(Default)]
struct Wires {
    at: BTreeMap<BlockPos, CableKind>,
    counts: BTreeMap<ChunkPos, usize>,
    touched: skeleton::Touched,
}

impl Wires {
    fn set(&mut self, pos: BlockPos, kind: Option<CableKind>) -> bool {
        if let Some(kind) = kind {
            if let Some(old) = self.at.insert(pos, kind) {
                if old != kind {
                    self.touched.note(pos, self.at.len());
                }
                return old != kind;
            }
            *self.counts.entry(pos.chunk()).or_default() += 1;
        } else {
            if self.at.remove(&pos).is_none() {
                return false;
            }
            let c = pos.chunk();
            let count = self.counts.get_mut(&c).expect("indexed cable chunk");
            *count -= 1;
            if *count == 0 {
                self.counts.remove(&c);
            }
        }
        self.touched.note(pos, self.at.len());
        true
    }

    fn reconcile(
        &mut self,
        c: ChunkPos,
        chunk: &Chunk,
        kinds: &BTreeMap<BlockId, CableKind>,
    ) -> bool {
        let mut found = 0;
        let mut changed = false;
        let origin = c.origin();
        let position = |p: mw_world::LocalPos| origin.offset([p.x.into(), p.y.into(), p.z.into()]);
        if chunk.palette().iter().any(|b| kinds.contains_key(b)) {
            for (local, block) in chunk.iter() {
                if let Some(&kind) = kinds.get(&block) {
                    found += 1;
                    changed |= self.set(position(local), Some(kind));
                }
            }
        }
        // After inserting every observed cable, a surplus can only be stale
        // positions. Equal counts before insertion would miss a moved cable.
        if self.counts.get(&c).copied().unwrap_or(0) > found {
            for (local, block) in chunk.iter() {
                if !kinds.contains_key(&block) {
                    changed |= self.set(position(local), None);
                }
            }
        }
        changed
    }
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

    /// Register a transformer block joining `high_tier` to the tier below it.
    pub fn register_transformer(&mut self, block: BlockId, high_tier: u8) {
        self.layout = None;
        self.transformers.register(block, high_tier);
    }

    pub fn is_transformer(&self, block: BlockId) -> bool {
        self.transformers.is_transformer(block)
    }

    /// `block` is another facing of `base` and also fills `cells`.
    pub(crate) fn note_body(
        &mut self,
        base: BlockId,
        block: BlockId,
        cells: &std::sync::Arc<[mw_world::body::Cell]>,
    ) {
        self.layout = None;
        self.transformers.note_body(base, block, cells);
    }

    /// Hold the transformer at `pos` open, or let it work. Returns whether that changed.
    pub(crate) fn hold_transformer(&mut self, pos: BlockPos, held: bool) -> bool {
        let changed = self.transformers.hold(pos, held);
        if changed {
            self.layout = None;
        }
        changed
    }

    /// Whether the transformer at `pos` works and has a cable of each of its two tiers on it.
    pub fn is_joined(&self, pos: BlockPos) -> bool {
        self.transformers.is_joined(pos, &self.wires.at)
    }

    pub fn is_diode(&self, block: BlockId) -> bool {
        self.diodes.is_diode(block)
    }

    pub(crate) fn positions(&self) -> impl Iterator<Item = BlockPos> + '_ {
        self.wires
            .at
            .keys()
            .copied()
            .chain(self.transformers.positions())
            .chain(self.diodes.positions())
            .chain(self.bus.positions())
    }

    pub fn len(&self) -> usize {
        self.wires.at.len()
    }

    pub fn is_empty(&self) -> bool {
        self.wires.at.is_empty()
    }

    /// Unloading terrain never breaks a cable. Reconcile the actual blocks
    /// on reload, including edits made while this chunk was absent.
    pub fn apply(&mut self, world: &World, events: &[WorldEvent]) -> bool {
        let mut changed = false;
        for event in events {
            match *event {
                WorldEvent::BlockChanged { pos, new, .. } => {
                    changed |= self.wires.set(pos, self.kinds.get(&new).copied());
                    changed |= self.transformers.set(pos, new);
                    changed |= self.switches.set(pos, new);
                    changed |= self.drives.set(pos, new);
                    changed |= self.diodes.set(pos, new);
                    changed |= self.bus.set(pos, new);
                    self.meters.set(pos, new);
                }
                WorldEvent::ChunkLoaded(c) => {
                    if let Some(chunk) = world.chunk(c) {
                        changed |= self.wires.reconcile(c, chunk, &self.kinds);
                        changed |= self.transformers.reconcile(c, chunk);
                        changed |= self.switches.reconcile(c, chunk);
                        changed |= self.drives.reconcile(c, chunk);
                        changed |= self.diodes.reconcile(c, chunk);
                        changed |= self.bus.reconcile(c, chunk);
                        self.meters.reconcile(c, chunk);
                    }
                }
                WorldEvent::ChunkUnloaded(_) => {}
            }
        }
        // An explicit empty apply invalidates the optional index as before.
        if changed || events.is_empty() {
            self.layout = None;
        }
        changed
    }

    /// Nodes follow cable position order, so every run builds the same network.
    /// Terminals with no cable on any face get a node of their own, unless a direct
    /// drive shares it with a touching machine.
    pub fn network(&self, terminals: &[BlockPos]) -> Network {
        self.build_network(terminals, &Bodies::default()).net
    }

    fn indexed_network(
        &self,
        terminals: &[BlockPos],
        bodies: &Bodies,
    ) -> (Network, skeleton::CableIndex) {
        let built = self.build_network(terminals, bodies);
        self.upkeep.set(built.stations.into_values().collect());
        (built.net, built.index)
    }
}
