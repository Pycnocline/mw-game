//! Read-only models of generator and storage blocks for windows.
//!
//! A window never reads the grid itself. It asks [`PowerBlocks::generator_view`] or
//! [`PowerBlocks::storage_view`] with the grid and the plant's latest
//! [`Allocation`](mw_power::Allocation) and gets plain numbers: all energy is in
//! milliunits, power in units per second, time in milliseconds. Putting fuel in
//! stays [`PowerBlocks::insert_fuel`].
use crate::power_blocks::{PowerBlocks, Terminal};
use crate::recipe::ItemId;
use crate::solar::FreeModel;
use mw_power::{Allocation, ChargeMode, Energy, Grid, Power};
use mw_world::BlockPos;

/// Why a generator could deliver nothing right now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SourceStall {
    /// Something overhead blocks the sun or the wind.
    Covered,
    /// Open to the sky, but it is night or calm.
    Lull,
    /// No flowing liquid beside a water wheel.
    NoFlow,
    /// The tank is empty.
    NoFuel,
}

/// A generator's tank and output.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GeneratorView {
    pub pos: BlockPos,
    pub max_output: Power,
    /// What it delivers now.
    pub output: Power,
    /// What it could deliver now: a free source's current supply, or its maximum.
    pub available: Power,
    /// Why `available` is nothing; `None` when it can deliver.
    pub stall: Option<SourceStall>,
    /// A free source (sun, wind) has no tank.
    pub free: bool,
    pub fuel: Energy,
    pub fuel_cap: Energy,
    /// Accepted fuel items and the energy each gives.
    pub fuel_items: Vec<(ItemId, Energy)>,
    /// How long the tank lasts at the current output, or at full output when idle.
    /// `None` for free sources.
    pub runs_for_ms: Option<u64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trend {
    Idle,
    Charging,
    Discharging,
}

/// A battery's charge and what it is doing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StorageView {
    pub pos: BlockPos,
    pub stored: Energy,
    pub capacity: Energy,
    pub charge_rate: Power,
    pub discharge_rate: Power,
    pub leak: Power,
    pub mode: ChargeMode,
    pub trend: Trend,
    /// Time until full or empty at the current rates; `None` when idle.
    pub eta_ms: Option<u64>,
}

impl PowerBlocks {
    pub fn generator_view(
        &self,
        grid: &Grid,
        flows: &Allocation,
        pos: BlockPos,
    ) -> Option<GeneratorView> {
        let Terminal::Source(i, block) = *self.terminal(pos)? else {
            return None;
        };
        let kind = self.generator(block)?;
        let output = flows.source_out.get(i).copied().unwrap_or(0);
        let (fuel, cap, items) = match &kind.fuel {
            Some(f) => (grid.fuel(i), f.tank, f.values.clone()),
            None => (0, 0, Vec::new()),
        };
        let rate = if output > 0 { output } else { kind.max_output };
        let runs_for_ms = kind.fuel.as_ref().map(|_| fuel / rate.max(1));
        let available = match kind.fuel {
            Some(_) => kind.max_output,
            None => grid.free_output(i),
        };
        let stall = match kind.free {
            _ if available > 0 && (kind.fuel.is_none() || fuel > 0) => None,
            Some(FreeModel::Flow { .. }) => Some(SourceStall::NoFlow),
            Some(f) if f.uses_sky() && self.covered(pos) => Some(SourceStall::Covered),
            Some(_) => Some(SourceStall::Lull),
            None => kind.fuel.as_ref().map(|_| SourceStall::NoFuel),
        };
        Some(GeneratorView {
            pos,
            stall,
            max_output: kind.max_output,
            output,
            available,
            free: kind.fuel.is_none(),
            fuel,
            fuel_cap: cap,
            fuel_items: items,
            runs_for_ms,
        })
    }

    pub fn storage_view(
        &self,
        grid: &Grid,
        flows: &Allocation,
        pos: BlockPos,
    ) -> Option<StorageView> {
        let Terminal::Store(i, _) = *self.terminal(pos)? else {
            return None;
        };
        let spec = grid.spec().stores.get(i)?;
        let stored = grid.stored(i);
        let into = flows.store_in.get(i).copied().unwrap_or(0);
        let out = flows.store_out.get(i).copied().unwrap_or(0);
        let drain = out + spec.leak;
        let (trend, eta_ms) = if into > drain {
            (
                Trend::Charging,
                Some((spec.capacity - stored) / (into - drain)),
            )
        } else if drain > into && stored > 0 {
            (Trend::Discharging, Some(stored / (drain - into)))
        } else {
            (Trend::Idle, None)
        };
        Some(StorageView {
            pos,
            stored,
            capacity: spec.capacity,
            charge_rate: into,
            discharge_rate: out,
            leak: spec.leak,
            mode: spec.charge,
            trend,
            eta_ms,
        })
    }
}
