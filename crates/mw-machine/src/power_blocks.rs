//! Generators and storage as block entities. Placing one adds a source or a store
//! to the grid, breaking it retires that terminal. Indexes are never reused.

use crate::cables::Network;
use crate::recipe::ItemId;
use crate::solar::{sky_open, sun_permille, FreeModel};
use mw_power::{ChargeMode, Energy, Grid, Port, Power, Source, SourceKind, Store};
use mw_world::{BlockAccess, BlockId, BlockPos, WorldEvent};
use std::collections::BTreeMap;
use std::sync::{Arc, Weak};

/// A fuel tank: items turn into energy at a fixed value each.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FuelSpec {
    pub tank: Energy,
    /// Milliunits released by one item.
    pub values: Vec<(ItemId, Energy)>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GeneratorKind {
    pub tier: u8,
    pub width: u8,
    pub max_output: Power,
    pub priority: u8,
    /// `None` is a free source such as sun or wind, whose output is set from outside.
    pub fuel: Option<FuelSpec>,
    /// How a free source (no fuel) gets its output. `None` leaves it to the caller.
    pub free: Option<FreeModel>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StorageKind {
    pub tier: u8,
    pub width: u8,
    /// Milliunits.
    pub capacity: Energy,
    pub leak: Power,
    pub charge: ChargeMode,
    pub priority: u8,
}

/// Cells above a panel that are checked for open sky.
const SKY_LIMIT: i32 = 64;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Terminal {
    Source(usize, BlockId),
    Store(usize),
}

#[derive(Default)]
pub struct PowerBlocks {
    layout: Arc<()>,
    suns: usize,
    generators: BTreeMap<BlockId, GeneratorKind>,
    storages: BTreeMap<BlockId, StorageKind>,
    at: BTreeMap<BlockPos, Terminal>,
    /// Open sky above each sun-driven source.
    sky: BTreeMap<BlockPos, bool>,
    next_seq: u32,
    /// Saved fuel or charge (milliunits) waiting for its block to appear.
    parked: BTreeMap<BlockPos, Energy>,
}

impl PowerBlocks {
    pub(crate) fn layout_token(&self) -> Weak<()> {
        Arc::downgrade(&self.layout)
    }

    pub(crate) fn has_parked(&self, pos: BlockPos) -> bool {
        self.parked.contains_key(&pos)
    }

    pub fn register_generator(&mut self, block: BlockId, kind: GeneratorKind) {
        self.layout = Arc::default();
        if self.generators.insert(block, kind).is_some() {
            self.suns = self.at.values().filter(|t| self.is_sun(**t)).count();
        }
    }

    pub fn register_storage(&mut self, block: BlockId, kind: StorageKind) {
        self.layout = Arc::default();
        self.storages.insert(block, kind);
    }

    pub fn is_terminal(&self, block: BlockId) -> bool {
        self.generators.contains_key(&block) || self.storages.contains_key(&block)
    }

    /// Saved energy for positions whose block does not exist yet.
    pub fn parked(&self) -> impl Iterator<Item = (&BlockPos, &Energy)> {
        self.parked.iter()
    }

    /// Keep saved fuel or charge for the block that will appear at `pos`.
    pub fn park(&mut self, pos: BlockPos, energy: Energy) {
        self.parked.insert(pos, energy);
    }

    /// Fuel in each generator tank and charge in each store, by position. Free
    /// sources hold nothing and are left out.
    pub fn energy_levels(&self, grid: &Grid) -> Vec<(BlockPos, Energy)> {
        self.at
            .iter()
            .filter_map(|(pos, t)| match *t {
                Terminal::Source(i, block) => self
                    .generators
                    .get(&block)
                    .and_then(|g| g.fuel.as_ref())
                    .map(|_| (*pos, grid.fuel(i))),
                Terminal::Store(i) => Some((*pos, grid.stored(i))),
            })
            .collect()
    }

    pub(crate) fn terminal(&self, pos: BlockPos) -> Option<&Terminal> {
        self.at.get(&pos)
    }

    pub(crate) fn generator(&self, block: BlockId) -> Option<&GeneratorKind> {
        self.generators.get(&block)
    }

    pub fn positions(&self) -> Vec<BlockPos> {
        self.at.keys().copied().collect()
    }

    pub fn source_at(&self, pos: BlockPos) -> Option<usize> {
        match self.at.get(&pos) {
            Some(Terminal::Source(i, _)) => Some(*i),
            _ => None,
        }
    }

    pub fn store_at(&self, pos: BlockPos) -> Option<usize> {
        match self.at.get(&pos) {
            Some(Terminal::Store(i)) => Some(*i),
            _ => None,
        }
    }

    /// Apply world events in order. Returns true if any terminal came or went, in
    /// which case the caller rebuilds the network.
    pub fn sync(
        &mut self,
        grid: &mut Grid,
        node_of: impl Fn(BlockPos) -> usize,
        events: &[WorldEvent],
    ) -> bool {
        self.layout = Arc::default();
        let mut changed = false;
        for event in events {
            let WorldEvent::BlockChanged { pos, new, .. } = *event else {
                continue;
            };
            self.sky.remove(&pos);
            let saved = self.parked.remove(&pos);
            if let Some(t) = self.at.remove(&pos) {
                self.suns -= usize::from(self.is_sun(t));
                match t {
                    Terminal::Source(i, _) => grid.retire_source(i),
                    Terminal::Store(i) => grid.retire_store(i),
                };
                changed = true;
            }
            let seq = self.next_seq;
            let port = |tier, width| Port {
                node: node_of(pos),
                tier,
                width,
                seq,
            };
            if let Some(g) = self.generators.get(&new) {
                let kind = if g.fuel.is_some() {
                    SourceKind::Fuel
                } else {
                    SourceKind::Free
                };
                let src = Source {
                    port: port(g.tier, g.width),
                    kind,
                    priority: g.priority,
                    max_output: g.max_output,
                };
                let i = grid.add_source(src);
                if let (Some(e), Some(fuel)) = (saved, g.fuel.as_ref()) {
                    grid.add_fuel(i, e.min(fuel.tank));
                }
                self.suns += usize::from(g.free == Some(FreeModel::Sun));
                self.at.insert(pos, Terminal::Source(i, new));
            } else if let Some(s) = self.storages.get(&new) {
                let store = Store {
                    port: port(s.tier, s.width),
                    capacity: s.capacity,
                    leak: s.leak,
                    charge: s.charge,
                    priority: s.priority,
                };
                let i = grid.add_store(store);
                if let Some(e) = saved {
                    grid.set_stored(i, e.min(s.capacity));
                }
                self.at.insert(pos, Terminal::Store(i));
            } else {
                continue;
            }
            self.next_seq += 1;
            changed = true;
        }
        changed
    }

    /// Re-read the sky above every sun-driven source whose column saw a change, and
    /// check newly placed ones. Call after [`PowerBlocks::sync`].
    pub fn refresh_sky(&mut self, world: &dyn BlockAccess, events: &[WorldEvent]) {
        if !self.has_sun() {
            return;
        }
        let suns: Vec<BlockPos> = self
            .at
            .iter()
            .filter(|(_, t)| self.is_sun(**t))
            .map(|(p, _)| *p)
            .collect();
        for pos in suns {
            let touched = events.iter().any(|e| {
                matches!(*e, WorldEvent::BlockChanged { pos: p, .. }
                    if p.x == pos.x && p.z == pos.z && p.y >= pos.y)
                    || matches!(*e, WorldEvent::ChunkLoaded(_))
            });
            if touched || !self.sky.contains_key(&pos) {
                self.sky.insert(pos, sky_open(world, pos, SKY_LIMIT));
            }
        }
    }

    fn is_sun(&self, t: Terminal) -> bool {
        matches!(t, Terminal::Source(_, b)
            if self.generators.get(&b).is_some_and(|g| g.free == Some(FreeModel::Sun)))
    }

    /// Set every sun-driven source's output for game time `ms`.
    pub fn apply_free(&self, grid: &mut Grid, ms: u64) {
        for (pos, t) in &self.at {
            let Terminal::Source(i, b) = *t else { continue };
            let Some(g) = self.generators.get(&b) else {
                continue;
            };
            if g.free == Some(FreeModel::Sun) {
                let open = self.sky.get(pos).copied().unwrap_or(false);
                let out = if open {
                    g.max_output * sun_permille(ms) / 1000
                } else {
                    0
                };
                grid.set_free_output(i, out);
            }
        }
    }

    /// Whether any sun-driven source exists, so the factory knows to step by seconds.
    pub fn has_sun(&self) -> bool {
        self.suns != 0
    }

    /// Move terminals to their nodes in a rebuilt network, with one grid rebuild.
    pub fn rewire(&self, grid: &mut Grid, net: &Network) {
        let (mut sources, mut stores) = (Vec::new(), Vec::new());
        for (pos, t) in &self.at {
            let Some(&node) = net.attach.get(pos) else {
                continue;
            };
            match *t {
                Terminal::Source(i, _) => sources.push((i, node)),
                Terminal::Store(i) => stores.push((i, node)),
            }
        }
        grid.set_terminal_nodes(&sources, &stores);
    }

    /// Put fuel items into the tank at `pos`. Returns how many were taken.
    pub fn insert_fuel(&self, grid: &mut Grid, pos: BlockPos, item: ItemId, n: u32) -> u32 {
        let Some(Terminal::Source(i, block)) = self.at.get(&pos).copied() else {
            return 0;
        };
        let Some(fuel) = self.generators.get(&block).and_then(|g| g.fuel.as_ref()) else {
            return 0;
        };
        let Some(&(_, value)) = fuel.values.iter().find(|v| v.0 == item) else {
            return 0;
        };
        let room = fuel.tank.saturating_sub(grid.fuel(i));
        let taken = u64::from(n).min(room / value.max(1));
        grid.add_fuel(i, taken * value);
        taken as u32
    }
}
