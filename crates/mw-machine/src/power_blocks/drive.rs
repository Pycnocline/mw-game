//! Wheels that drive a machine directly. Mechanical drive only knows turning or
//! not: a driven wheel with any output gives the one machine a full port of the
//! machine's tier, up to what the wheel can carry.

use super::{GeneratorKind, PowerBlocks, Terminal};
use crate::cables::Network;
use crate::solar::FreeModel;
use mw_power::{rated_power, Grid, Power};
use mw_world::BlockPos;
use std::collections::{BTreeMap, BTreeSet};

/// The tier of machine every wheel and wind hub can run directly.
const DRIVE_TIER: u8 = 1;
/// The tier a metal water wheel reaches.
const METAL_WHEEL_TIER: u8 = 2;

/// The highest machine tier a source of this kind drives: water wheels above the
/// wooden one reach further than wind hubs.
fn drive_cap(g: &GeneratorKind) -> u8 {
    let water = matches!(g.free, Some(FreeModel::Flow { .. }));
    if water && g.tier >= DRIVE_TIER {
        METAL_WHEEL_TIER
    } else {
        DRIVE_TIER
    }
}

#[derive(Default)]
pub(super) struct Driven {
    /// Driving sources, with the tier each one runs its machine at.
    at: BTreeMap<BlockPos, u8>,
    /// What terrain alone gives each water wheel, driven or not.
    natural: BTreeMap<BlockPos, Power>,
}

impl Driven {
    /// The output to hand the grid for a source giving `natural` on its own.
    pub(super) fn boost(&self, pos: BlockPos, natural: Power) -> Power {
        match self.at.get(&pos) {
            Some(&tier) if natural > 0 => rated_power(tier),
            _ => natural,
        }
    }

    /// Remember a terrain-driven output and return what the grid should hold.
    pub(super) fn note(&mut self, pos: BlockPos, natural: Power) -> Power {
        self.natural.insert(pos, natural);
        self.boost(pos, natural)
    }
}

impl PowerBlocks {
    /// Whether the source at `pos` turns: a wind hub under open sky, or a water
    /// wheel the terrain is feeding. Read from the terrain alone, not from the
    /// output at this second, so it does not depend on how time is sliced.
    pub fn is_turning(&self, grid: &Grid, pos: BlockPos) -> bool {
        let Some(&Terminal::Source(i, _)) = self.at.get(&pos) else {
            return false;
        };
        match self.sky.mask(pos) {
            Some(shade) => shade == 0,
            None => grid.free_output(i) > 0,
        }
    }

    /// Take over which wheels drive a machine after the network was rebuilt.
    /// `tiers` holds the tier of the machine on each grid node; other devices
    /// count as tier 1. A node with a battery on it is not a direct drive, or the
    /// battery would charge from the boosted output.
    pub(super) fn rebind_driven(
        &mut self,
        grid: &mut Grid,
        net: &Network,
        tiers: &BTreeMap<usize, u8>,
    ) {
        let stores: BTreeSet<usize> = self
            .at
            .iter()
            .filter(|(_, t)| matches!(t, Terminal::Store(..)))
            .filter_map(|(p, _)| net.attach.get(p).copied())
            .collect();
        let next: BTreeMap<BlockPos, u8> = net
            .driven
            .iter()
            .filter_map(|&p| {
                let node = *net.attach.get(&p)?;
                let &Terminal::Source(_, block) = self.at.get(&p)? else {
                    return None;
                };
                let cap = drive_cap(self.generators.get(&block)?);
                let machine = tiers.get(&node).copied().unwrap_or(DRIVE_TIER);
                (!stores.contains(&node)).then_some((p, machine.clamp(DRIVE_TIER, cap)))
            })
            .collect();
        let at = &self.at;
        self.drive.natural.retain(|p, _| at.contains_key(p));
        // Drives that stopped, plus every current one: a source added by the last
        // sync still has its own rating.
        let touched: BTreeSet<BlockPos> =
            self.drive.at.keys().chain(next.keys()).copied().collect();
        self.drive.at = next;
        for pos in touched {
            let Some(&Terminal::Source(i, block)) = self.at.get(&pos) else {
                continue;
            };
            let Some(g) = self.generators.get(&block) else {
                continue;
            };
            let (tier, max_output) = match self.drive.at.get(&pos) {
                Some(&drive) => (drive, g.max_output.max(rated_power(drive))),
                None => (g.tier, g.max_output),
            };
            grid.set_source_rating(i, tier, max_output);
            // Wind hubs are refreshed every second; water wheels only when the
            // terrain changes, so reapply what they last read.
            if let Some(&natural) = self.drive.natural.get(&pos) {
                grid.set_free_output(i, self.drive.boost(pos, natural));
            }
        }
    }
}
