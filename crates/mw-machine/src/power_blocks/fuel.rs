//! Fuel intake of generator blocks: items put in by hand, and fluid generators
//! whose fuel comes from a machine tank (see [`crate::fuel_feed`]).

use super::{FuelSpec, GeneratorKind, PowerBlocks, Terminal};
use crate::recipe::ItemId;
use crate::solar::FreeModel;
use mw_power::Grid;
use mw_world::{BlockId, BlockPos};

impl PowerBlocks {
    /// A generator that burns fluid from its machine's first input tank.
    pub fn register_fluid_generator(
        &mut self,
        block: BlockId,
        mut kind: GeneratorKind,
        fuel: crate::fuel_feed::FluidFuel,
    ) {
        // A top-up rounds up to whole millilitres, so leave room for one more.
        let slack = fuel.values.iter().map(|v| v.1).max().unwrap_or(0);
        kind.fuel = Some(FuelSpec {
            tank: fuel.buffer + slack,
            values: Vec::new(),
        });
        self.register_generator(block, kind);
        self.fluid_fuel.insert(block, fuel);
    }

    /// Let `variant` (a different look of `base`) be the same generator, storage and fuel feed.
    pub fn alias(&mut self, base: BlockId, variant: BlockId) {
        if let Some(kind) = self.generators.get(&base).cloned() {
            self.register_generator(variant, kind);
        }
        if let Some(kind) = self.storages.get(&base).cloned() {
            self.register_storage(variant, kind);
        }
        if let Some(fuel) = self.fluid_fuel.get(&base).cloned() {
            self.fluid_fuel.insert(variant, fuel);
        }
        if let Some(&energy) = self.manual.get(&base) {
            self.manual.insert(variant, energy);
        }
    }

    /// 电池、烧物品的发电机和创造电源，这些不看周围。手摇、烧流体和看天气的不算。
    pub(crate) fn is_portable(&self, block: BlockId) -> bool {
        let source = self.generators.get(&block).is_some_and(|g| {
            let burns = g.fuel.as_ref().is_some_and(|f| !f.values.is_empty());
            burns || g.free == Some(FreeModel::Constant)
        });
        let bound = self.fluid_fuel.contains_key(&block) || self.manual.contains_key(&block);
        self.storages.contains_key(&block) || source && !bound
    }

    pub(crate) fn fluid_fuel(&self, block: BlockId) -> Option<&crate::fuel_feed::FluidFuel> {
        self.fluid_fuel.get(&block)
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

    /// A generator the player turns by hand: each turn adds `energy` (milliunits) to its buffer.
    pub fn register_manual(&mut self, block: BlockId, energy: mw_power::Energy) {
        self.manual.insert(block, energy);
    }

    /// Whether the block at `pos` is a hand-turned generator.
    pub fn is_manual(&self, pos: BlockPos) -> bool {
        matches!(self.at.get(&pos), Some(Terminal::Source(_, b)) if self.manual.contains_key(b))
    }

    /// Turn the hand generator at `pos` once. Returns whether any energy fitted in the buffer.
    pub fn turn(&self, grid: &mut Grid, pos: BlockPos) -> bool {
        let Some(Terminal::Source(i, block)) = self.at.get(&pos).copied() else {
            return false;
        };
        let (Some(&energy), Some(fuel)) = (
            self.manual.get(&block),
            self.generators.get(&block).and_then(|g| g.fuel.as_ref()),
        ) else {
            return false;
        };
        let added = energy.min(fuel.tank.saturating_sub(grid.fuel(i)));
        grid.add_fuel(i, added);
        added > 0
    }
}
