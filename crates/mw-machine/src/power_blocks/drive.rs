//! Wheels that drive a machine directly. Mechanical drive only knows turning or
//! not: a driven wheel with any output gives the one machine a full port.

use super::{PowerBlocks, Terminal};
use crate::cables::Network;
use mw_power::{rated_power, Grid, Power};
use mw_world::BlockPos;
use std::collections::{BTreeMap, BTreeSet};

/// The tier of machine a direct drive can run.
const DRIVE_TIER: u8 = 1;

#[derive(Default)]
pub(super) struct Driven {
    at: BTreeSet<BlockPos>,
    /// What terrain alone gives each water wheel, driven or not.
    natural: BTreeMap<BlockPos, Power>,
}

impl Driven {
    /// The output to hand the grid for a source giving `natural` on its own.
    pub(super) fn boost(&self, pos: BlockPos, natural: Power) -> Power {
        if natural > 0 && self.at.contains(&pos) {
            rated_power(DRIVE_TIER)
        } else {
            natural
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

    /// Take over which wheels drive a machine after the network was rebuilt. A
    /// node with a battery on it is not a direct drive, or the battery would
    /// charge from the boosted output.
    pub(super) fn rebind_driven(&mut self, grid: &mut Grid, net: &Network) {
        let stores: BTreeSet<usize> = self
            .at
            .iter()
            .filter(|(_, t)| matches!(t, Terminal::Store(..)))
            .filter_map(|(p, _)| net.attach.get(p).copied())
            .collect();
        let next: BTreeSet<BlockPos> = net
            .driven
            .iter()
            .filter(|p| net.attach.get(p).is_some_and(|n| !stores.contains(n)))
            .copied()
            .collect();
        let at = &self.at;
        self.drive.natural.retain(|p, _| at.contains_key(p));
        // Drives that stopped, plus every current one: a source added by the last
        // sync still has its own rating.
        let touched: Vec<BlockPos> = self.drive.at.union(&next).copied().collect();
        self.drive.at = next;
        for pos in touched {
            let Some(&Terminal::Source(i, block)) = self.at.get(&pos) else {
                continue;
            };
            let Some(g) = self.generators.get(&block) else {
                continue;
            };
            let (tier, max_output) = if self.drive.at.contains(&pos) {
                let floor = rated_power(DRIVE_TIER);
                (g.tier.max(DRIVE_TIER), g.max_output.max(floor))
            } else {
                (g.tier, g.max_output)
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
