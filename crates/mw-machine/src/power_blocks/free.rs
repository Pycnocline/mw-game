//! Free sources: sun-driven output each second, and creative sources whose tier is set by hand.
//! A creative source (`FreeModel::Constant`) gives the rated power of one port of its tier (10 x 3^tier); the tier
//! comes from the block's kind until someone changes it.

use super::{GeneratorKind, PowerBlocks, Terminal};
use crate::factory::Factory;
use crate::solar::FreeModel;
use mw_power::{rated_power, Grid, Power};
use mw_world::{BlockPos, Precipitation, PrecipitationAt, WorldEvent};
use std::collections::BTreeMap;

/// What the host last said about the weather; clouds dim sun sources.
#[derive(Default)]
pub(super) struct Weather {
    precipitating: bool,
    at: Option<PrecipitationAt>,
}

impl Weather {
    /// Sun output under cloud is two fifths; dry regions stay clear.
    fn dimmed(&self, pos: BlockPos, permille: u64) -> u64 {
        let cloudy = self.precipitating
            && self
                .at
                .as_ref()
                .is_none_or(|at| at(pos) != Precipitation::None);
        if cloudy {
            permille * 2 / 5
        } else {
            permille
        }
    }
}

/// Highest tier a creative source can be set to.
pub const CREATIVE_MAX_TIER: u8 = 7;

/// Tier and maximum output of a source at `pos`: the hand-set tier for a creative source,
/// else what its kind says.
pub(super) fn spec(set: &BTreeMap<BlockPos, u8>, pos: BlockPos, g: &GeneratorKind) -> (u8, Power) {
    match (g.free, set.get(&pos)) {
        (Some(FreeModel::Constant), Some(&t)) => (t, rated_power(t)),
        _ => (g.tier, g.max_output),
    }
}

impl PowerBlocks {
    /// Set every sun-driven source's output for game time `ms`.
    pub fn apply_free(&self, grid: &mut Grid, ms: u64) {
        for (source, power) in self.free_changes(grid, ms) {
            grid.set_free_output(source, power);
        }
    }

    /// Sun-driven sources whose output at game time `ms` differs from what the
    /// grid holds. Empty through the night and most of the day, so the caller
    /// need not borrow the grid for writing, which revokes settled power grants.
    pub fn free_changes(&self, grid: &Grid, ms: u64) -> Vec<(usize, Power)> {
        let mut last = None;
        let mut out = Vec::new();
        for (pos, open) in self.sky.panels() {
            let Some(&Terminal::Source(i, block)) = self.at.get(&pos) else {
                continue;
            };
            let Some(g) = self.generators.get(&block) else {
                continue;
            };
            let Some(free) = g.free.filter(|f| f.uses_sky()) else {
                continue;
            };
            let power = if open {
                let permille = match last {
                    Some((model, value)) if model == free => value,
                    _ => free.sky_permille(ms),
                };
                last = Some((free, permille));
                let permille = match free {
                    FreeModel::Sun => self.weather.dimmed(pos, permille),
                    _ => permille,
                };
                g.max_output * permille / 1000
            } else {
                0
            };
            let power = self.drive.boost(pos, power);
            if grid.free_output(i) != power {
                out.push((i, power));
            }
        }
        out
    }

    /// Whether something overhead is known to block the sky above `pos`.
    pub(crate) fn covered(&self, pos: BlockPos) -> bool {
        self.sky.mask(pos).is_some_and(|m| m != 0)
    }

    /// Whether any sun-driven source exists, so the factory knows to step by seconds.
    pub fn has_sun(&self) -> bool {
        !self.sky.is_empty()
    }

    /// Whether `pos` holds a creative source.
    pub fn is_creative_at(&self, pos: BlockPos) -> bool {
        matches!(self.at.get(&pos), Some(&Terminal::Source(_, b))
            if self.generators.get(&b).is_some_and(|g| g.free == Some(FreeModel::Constant)))
    }

    /// Tier of the creative source at `pos`.
    pub fn creative_tier(&self, pos: BlockPos) -> Option<u8> {
        let Some(&Terminal::Source(_, b)) = self.at.get(&pos) else {
            return None;
        };
        let g = self
            .generators
            .get(&b)
            .filter(|g| g.free == Some(FreeModel::Constant))?;
        Some(spec(&self.creative, pos, g).0)
    }

    /// Creative sources with a hand-set tier, in position order, for saving.
    pub fn creative_tiers(&self) -> Vec<(BlockPos, u8)> {
        self.creative.iter().map(|(&p, &t)| (p, t)).collect()
    }
}

impl Factory {
    /// Say whether it is raining or snowing somewhere, and what falls where.
    /// Takes effect from the next whole second of game time.
    pub fn set_weather(&mut self, precipitating: bool, at: PrecipitationAt) {
        self.power.weather = Weather {
            precipitating,
            at: Some(at),
        };
    }

    /// Set the tier of the creative source at `pos` (0 to 7) and rebuild the network at once.
    /// Returns the tier now in force, `None` when no creative source is there.
    pub fn set_creative_tier(&mut self, pos: BlockPos, tier: u8) -> Option<u8> {
        let &Terminal::Source(_, block) = self.power.at.get(&pos)? else {
            return None;
        };
        if !self.power.is_creative_at(pos) {
            return None;
        }
        let tier = tier.min(CREATIVE_MAX_TIER);
        self.power.creative.insert(pos, tier);
        self.replace_source(pos, block);
        Some(tier)
    }

    /// Restore a saved tier; the source is replaced when its block is already there.
    pub(crate) fn restore_creative_tier(&mut self, pos: BlockPos, tier: u8) {
        self.power.creative.insert(pos, tier.min(CREATIVE_MAX_TIER));
        if let Some(&Terminal::Source(_, block)) = self.power.at.get(&pos) {
            self.replace_source(pos, block);
        }
    }

    fn replace_source(&mut self, pos: BlockPos, block: mw_world::BlockId) {
        let event = [WorldEvent::BlockChanged {
            pos,
            old: block,
            new: block,
        }];
        // 接线会补上这次登记推迟的拓扑重算。
        let grid = self.plant.grid_mut();
        grid.defer_topology();
        self.power.sync(grid, |_| 0, &event);
        self.rewire_all();
    }
}
