//! Fuel intake of generator blocks: items put in by hand, and fluid generators
//! whose fuel comes from a machine tank (see [`crate::fuel_feed`]).

use super::{FuelSpec, GeneratorKind, PowerBlocks, Terminal};
use crate::recipe::ItemId;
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
}
