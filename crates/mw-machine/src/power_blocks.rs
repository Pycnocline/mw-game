//! Generators and storage as block entities. Placing one adds a source or a store
//! to the grid, breaking it retires that terminal. Indexes are never reused.

use crate::cables::Network;
use crate::recipe::ItemId;
use mw_power::{ChargeMode, Energy, Grid, Port, Power, Source, SourceKind, Store};
use mw_world::{BlockId, BlockPos, WorldEvent};
use std::collections::BTreeMap;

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
enum Terminal {
    Source(usize, BlockId),
    Store(usize),
}

#[derive(Default)]
pub struct PowerBlocks {
    generators: BTreeMap<BlockId, GeneratorKind>,
    storages: BTreeMap<BlockId, StorageKind>,
    at: BTreeMap<BlockPos, Terminal>,
    next_seq: u32,
}

impl PowerBlocks {
    pub fn register_generator(&mut self, block: BlockId, kind: GeneratorKind) {
        self.generators.insert(block, kind);
    }

    pub fn register_storage(&mut self, block: BlockId, kind: StorageKind) {
        self.storages.insert(block, kind);
    }

    pub fn is_terminal(&self, block: BlockId) -> bool {
        self.generators.contains_key(&block) || self.storages.contains_key(&block)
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
        let mut changed = false;
        for event in events {
            let WorldEvent::BlockChanged { pos, new, .. } = *event else {
                continue;
            };
            if let Some(t) = self.at.remove(&pos) {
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
                self.at
                    .insert(pos, Terminal::Source(grid.add_source(src), new));
            } else if let Some(s) = self.storages.get(&new) {
                let store = Store {
                    port: port(s.tier, s.width),
                    capacity: s.capacity,
                    leak: s.leak,
                    charge: s.charge,
                    priority: s.priority,
                };
                self.at.insert(pos, Terminal::Store(grid.add_store(store)));
            } else {
                continue;
            }
            self.next_seq += 1;
            changed = true;
        }
        changed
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
