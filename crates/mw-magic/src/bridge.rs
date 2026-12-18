use crate::essence::{Essence, Spectrum};
use crate::furnace::{dissolve_ms, FURNACE_POWER};
use std::collections::BTreeMap;

/// Energy units one 炽 gives in the burner.
pub const ENERGY_PER_HEAT: u64 = 4;
/// Most 炽 burned per second.
pub const BURNER_MAX_PER_S: u64 = 2;
const MILLI: u64 = 1000;

/// Essence burner: only 炽 burns. It outputs the one game energy unit; the owner
/// reports `max_output` to the grid as a fuel source and calls [`Burner::draw`]
/// with what the grid took.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Burner {
    /// 炽 waiting in the tank.
    pub heat: u64,
    /// Energy already released from a burned 炽 and not yet drawn, in milliunits.
    reserve: u64,
}

impl Burner {
    pub fn with_heat(heat: u64) -> Burner {
        Burner { heat, reserve: 0 }
    }

    pub fn max_output() -> u64 {
        BURNER_MAX_PER_S * ENERGY_PER_HEAT
    }

    /// Energy (milliunits) on offer for an interval: capped by rate and by fuel.
    pub fn available(&self, dt_ms: u64) -> u64 {
        let cap = Self::max_output() * dt_ms;
        cap.min(self.reserve + self.heat * ENERGY_PER_HEAT * MILLI)
    }

    /// Take `power` units per second for `dt_ms`, at most what is available.
    /// Returns the milliunits delivered. Burning is by whole 炽 as needed, so
    /// one long draw and many short ones deliver the same total.
    pub fn draw(&mut self, power: u64, dt_ms: u64) -> u64 {
        let want = power.min(Self::max_output()) * dt_ms;
        let got = want.min(self.available(dt_ms));
        let mut need = got.saturating_sub(self.reserve);
        self.reserve -= got - need;
        while need > 0 {
            self.heat -= 1;
            let unit = ENERGY_PER_HEAT * MILLI;
            let use_now = need.min(unit);
            self.reserve = unit - use_now;
            need -= use_now;
        }
        got
    }
}

/// A recipe item that makes more energy burned than the furnace spends.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Arbitrage {
    pub item: String,
    /// Milliunits spent dissolving.
    pub spent: u64,
    /// Milliunits from burning all its 炽.
    pub gained: u64,
}

/// Load-time check: for every item, dissolving in the furnace and burning its 炽
/// must lose energy. `gain_per_heat` is the burner's yield (use
/// [`ENERGY_PER_HEAT`]). Reports every offender, sorted by item.
///
/// This is the one-item check. Closed paths through recipes that return the same
/// goods are for the recipe level check, which owns the recipe table.
pub fn check_no_arbitrage(
    spectra: &BTreeMap<String, Spectrum>,
    gain_per_heat: u64,
) -> Result<(), Vec<Arbitrage>> {
    let bad: Vec<Arbitrage> = spectra
        .iter()
        .filter_map(|(item, s)| {
            let spent = FURNACE_POWER * dissolve_ms(s);
            let gained = u64::from(s[Essence::Heat]) * gain_per_heat * MILLI;
            (gained >= spent).then(|| Arbitrage {
                item: item.clone(),
                spent,
                gained,
            })
        })
        .collect();
    if bad.is_empty() {
        Ok(())
    } else {
        Err(bad)
    }
}
