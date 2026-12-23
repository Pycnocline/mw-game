//! Generators and storage as block entities. Placing one adds a source or a store
//! to the grid, breaking it retires that terminal. Indexes are never reused.

use crate::cables::Network;
use crate::recipe::ItemId;
use crate::solar::{FreeModel, PanelSky};
use free::spec as creative_spec;
use mw_power::{ChargeMode, Energy, Grid, Port, Power, Source, SourceKind, Store};
use mw_world::{BlockAccess, BlockId, BlockPos, WorldEvent};
use std::collections::{BTreeMap, BTreeSet};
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
    pub fuel: Option<FuelSpec>,
    /// Without fuel the source is free (sun, wind, ...); this says how it gets its output.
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Terminal {
    Source(usize, BlockId),
    Store(usize, BlockId),
}

#[derive(Default)]
pub struct PowerBlocks {
    layout: Arc<()>,
    generators: BTreeMap<BlockId, GeneratorKind>,
    storages: BTreeMap<BlockId, StorageKind>,
    at: BTreeMap<BlockPos, Terminal>,
    pub(crate) observed: crate::factory::Terminals,
    /// Open sky above each sun-driven source.
    pub(crate) sky: PanelSky,
    next_seq: u32,
    /// Creative sources whose tier was changed by hand (see `creative.rs`).
    pub(crate) creative: BTreeMap<BlockPos, u8>,
    controls: control::Controls,
    /// Saved fuel or charge (milliunits) waiting for its block to appear.
    parked: BTreeMap<BlockPos, Energy>,
    /// Fluid generators: what each block burns from its machine tank.
    fluid_fuel: BTreeMap<BlockId, crate::fuel_feed::FluidFuel>,
    /// Feeds already running, by position: (machine id, grid source).
    /// Blocks that count as flowing liquid.
    liquids: BTreeSet<BlockId>,
    /// Generators the player turns by hand, with the energy of one turn.
    manual: BTreeMap<BlockId, Energy>,
    pub(crate) feeds: BTreeMap<BlockPos, (usize, usize)>,
    site: site_terminal::Terminals,
    drive: drive::Driven,
    weather: free::Weather,
}

mod control;
mod drive;
mod free;
mod fuel;
mod site;
mod site_terminal;
pub use site_terminal::{SiteKind, SiteSpec};

impl PowerBlocks {
    pub(crate) fn layout_token(&self) -> Weak<()> {
        Arc::downgrade(&self.layout)
    }

    pub(crate) fn has_parked(&self, pos: BlockPos) -> bool {
        self.parked.contains_key(&pos)
    }

    pub fn register_generator(&mut self, block: BlockId, kind: GeneratorKind) {
        self.layout = Arc::default();
        let sun = kind.free.is_some_and(FreeModel::uses_sky);
        if self.generators.insert(block, kind).is_some() {
            for (&pos, &terminal) in &self.at {
                if matches!(terminal, Terminal::Source(_, b) if b == block) {
                    if sun {
                        self.sky.add(pos, block);
                    } else {
                        self.sky.remove(pos);
                    }
                }
            }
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

    /// Take back energy parked at `pos` that no block has claimed.
    pub(crate) fn unpark(&mut self, pos: BlockPos) -> Option<Energy> {
        self.parked.remove(&pos)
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
                Terminal::Store(i, _) => Some((*pos, grid.stored(i))),
            })
            .collect()
    }

    pub(crate) fn terminal(&self, pos: BlockPos) -> Option<&Terminal> {
        self.at.get(&pos)
    }

    pub(crate) fn generator(&self, block: BlockId) -> Option<&GeneratorKind> {
        self.generators.get(&block)
    }

    pub(crate) fn attachments<'a>(
        &'a self,
        grid: &'a Grid,
    ) -> impl Iterator<Item = (u32, BlockPos)> + 'a {
        let spec = grid.spec();
        self.at.iter().map(move |(&pos, &t)| {
            let seq = match t {
                Terminal::Source(i, _) => spec.sources[i].port.seq,
                Terminal::Store(i, _) => spec.stores[i].port.seq,
            };
            (seq, pos)
        })
    }

    pub fn positions(&self) -> Vec<BlockPos> {
        let mut all: Vec<BlockPos> = self.at.keys().copied().collect();
        all.extend(self.site.positions());
        all
    }

    pub fn source_at(&self, pos: BlockPos) -> Option<usize> {
        match self.at.get(&pos) {
            Some(Terminal::Source(i, _)) => Some(*i),
            _ => None,
        }
    }

    pub fn store_at(&self, pos: BlockPos) -> Option<usize> {
        match self.at.get(&pos) {
            Some(Terminal::Store(i, _)) => Some(*i),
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
            let saved = self.parked.remove(&pos);
            if let Some(t) = self.at.remove(&pos) {
                self.sky.remove(pos);
                self.observed.remove(pos);
                match t {
                    Terminal::Source(i, _) => grid.retire_source(i),
                    Terminal::Store(i, _) => grid.retire_store(i),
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
                let (tier, max_output) = creative_spec(&self.creative, pos, g);
                let src = Source {
                    port: port(tier, g.width),
                    kind,
                    priority: self.controls.at(pos).unwrap_or(g.priority),
                    max_output,
                };
                let i = grid.add_source(src);
                if let (Some(e), Some(fuel)) = (saved, g.fuel.as_ref()) {
                    grid.add_fuel(i, e.min(fuel.tank));
                }
                if g.free.is_some_and(FreeModel::uses_sky) {
                    self.sky.add(pos, new);
                }
                g.free.inspect(|f| f.seed(grid, i, max_output));
                self.at.insert(pos, Terminal::Source(i, new));
            } else if let Some(s) = self.storages.get(&new) {
                let store = Store {
                    port: port(s.tier, s.width),
                    capacity: s.capacity,
                    leak: s.leak,
                    charge: s.charge,
                    priority: self.controls.at(pos).unwrap_or(s.priority),
                    shared: None,
                };
                let i = grid.add_store(store);
                if let Some(e) = saved {
                    grid.set_stored(i, e.min(s.capacity));
                }
                self.at.insert(pos, Terminal::Store(i, new));
            } else {
                continue;
            }
            self.observed.insert(pos, new);
            self.next_seq += 1;
            changed = true;
        }
        changed
    }

    /// Re-read the sky above every sun-driven source whose column saw a change, and
    /// check newly placed ones. Call after [`PowerBlocks::sync`].
    pub fn refresh_sky(&mut self, world: &dyn BlockAccess, events: &[WorldEvent]) {
        if self.has_sun() {
            self.sky.refresh(world, events);
        }
    }

    /// Move terminals to their nodes in a rebuilt network, with one grid rebuild.
    /// `tiers` is [`crate::Factory::driven_tiers`] of the same network.
    pub fn rewire(&mut self, grid: &mut Grid, net: &Network, tiers: &BTreeMap<usize, u8>) {
        self.bind(grid, net, tiers);
    }

    pub(crate) fn bind(&mut self, grid: &mut Grid, net: &Network, tiers: &BTreeMap<usize, u8>) {
        let attach = &net.attach;
        let (mut sources, mut stores) = (Vec::new(), Vec::new());
        for (pos, t) in &self.at {
            let Some(&node) = attach.get(pos) else {
                continue;
            };
            match *t {
                Terminal::Source(i, _) => sources.push((i, node)),
                Terminal::Store(i, _) => stores.push((i, node)),
            }
        }
        self.site.rewire(attach, &mut sources, &mut stores);
        grid.set_terminal_nodes(&sources, &stores);
        self.rebind_driven(grid, net, tiers);
    }
}
