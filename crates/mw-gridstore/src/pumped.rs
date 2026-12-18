//! Each milliunit has 4,140 subunits. This common scale makes both
//! pump gains and both inverse turbine efficiencies integral.
mod save;
use crate::{bounded, Mu, Units};
const SCALE: u128 = 4_140;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Unit {
    pub tier: u8,
    pub port_cap: Units,
    pub efficiency_pct: u64,
    pub pump: bool,
}
pub const PUMP_T2: Unit = Unit {
    tier: 2,
    port_cap: 90,
    efficiency_pct: 80,
    pump: true,
};
pub const TURBINE_T2: Unit = Unit {
    tier: 2,
    port_cap: 90,
    efficiency_pct: 90,
    pump: false,
};
pub const PUMP_T4: Unit = Unit {
    tier: 4,
    port_cap: 810,
    efficiency_pct: 85,
    pump: true,
};
pub const TURBINE_T4: Unit = Unit {
    tier: 4,
    port_cap: 810,
    efficiency_pct: 92,
    pump: false,
};
const TYPES: [Unit; 4] = [PUMP_T4, PUMP_T2, TURBINE_T4, TURBINE_T2];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum HeadPolicy {
    #[default]
    Recompute,
    BookKeep,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Station {
    max_water: u64,
    head: u32,
    policy: HeadPolicy,
    broken: bool,
    // Anchor changes only when the water quantity changes. Temporary
    // head edits, even zero head, cannot round away the original water.
    anchor_head: u32,
    anchor_ticks: u128,
    units: [u32; 4],
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct StationStep {
    pub drawn_mu: Mu,
    pub delivered_mu: Mu,
    pub stored_delta_mu: i64,
}

impl Station {
    /// Starts with one tier-two pair. Use set_units for a different assembly.
    pub fn new(max_water: u64, head: u32, policy: HeadPolicy) -> Self {
        Self {
            max_water,
            head,
            policy,
            broken: false,
            anchor_ticks: 0,
            anchor_head: head.max(1),
            units: [0, 1, 0, 1],
        }
    }
    /// Invalid equipment leaves the whole previous assembly untouched.
    pub fn set_units(&mut self, units: &[Unit]) -> bool {
        let mut counts = [0u32; 4];
        for unit in units {
            let Some(i) = TYPES.iter().position(|u| u == unit) else {
                return false;
            };
            let Some(n) = counts[i].checked_add(1) else {
                return false;
            };
            counts[i] = n;
        }
        self.units = counts;
        true
    }
    pub fn set_broken(&mut self, broken: bool) {
        self.broken = broken
    }
    fn max_ticks(&self) -> u128 {
        (u128::from(self.max_water) * u128::from(self.head) * 9000).min(i64::MAX as u128) * SCALE
    }
    fn stored_ticks(&self) -> u128 {
        (self.anchor_ticks * u128::from(self.head) / u128::from(self.anchor_head))
            .min(self.max_ticks())
    }
    pub fn stored_mu(&self) -> Mu {
        (self.stored_ticks() / SCALE) as u64
    }
    pub fn max_units(&self) -> u64 {
        (self.max_ticks() / (1000 * SCALE)) as u64
    }
    pub fn stored_units(&self) -> u64 {
        self.stored_mu() / 1000
    }
    pub fn water(&self) -> u64 {
        (self.anchor_ticks / (u128::from(self.anchor_head) * 9000 * SCALE)) as u64
    }
    pub fn set_water(&mut self, water: u64) {
        self.anchor_head = self.head.max(1);
        self.anchor_ticks =
            (u128::from(water.min(self.max_water)) * u128::from(self.anchor_head) * 9000)
                .min(i64::MAX as u128)
                * SCALE;
    }
    pub fn set_head(&mut self, head: u32) {
        let held = self.stored_ticks();
        self.head = head;
        if self.policy == HeadPolicy::BookKeep {
            self.anchor_ticks = held.min(self.max_ticks());
            self.anchor_head = head.max(1);
        }
    }
    /// Preview the most efficient installed pair, which is dispatched first.
    pub fn round_trip_permille(&self) -> u64 {
        let best = |pump| {
            TYPES
                .iter()
                .zip(self.units)
                .filter(|(u, n)| u.pump == pump && *n > 0)
                .map(|(u, _)| u.efficiency_pct)
                .max()
                .unwrap_or(0)
        };
        best(true) * best(false) / 10
    }

    fn rates(&self, pump: bool, mut offer: u64) -> [(u64, u128); 2] {
        let start = if pump { 0 } else { 2 };
        std::array::from_fn(|j| {
            let k = start + j;
            let u = TYPES[k];
            let power = offer.min(u.port_cap * u64::from(self.units[k]));
            offer -= power;
            let eff = u128::from(u.efficiency_pct);
            let factor = if pump {
                SCALE * eff / 100
            } else {
                SCALE * 100 / eff
            };
            (power, factor)
        })
    }

    /// Discharge has priority, so opposing requests never cycle energy.
    pub fn advance(
        &mut self,
        dt_ms: u64,
        pump_supply: Units,
        turbine_demand: Units,
    ) -> StationStep {
        let mut out = StationStep::default();
        if self.broken || self.head == 0 || dt_ms == 0 {
            return out;
        }
        let pump = turbine_demand == 0;
        let rates = self.rates(pump, if pump { pump_supply } else { turbine_demand });
        let per_ms: u128 = rates.iter().map(|&(p, k)| u128::from(p) * k).sum();
        if per_ms == 0 {
            return out;
        }
        let old = self.stored_ticks();
        let budget = if pump { self.max_ticks() - old } else { old };
        let full = (budget / per_ms).min(u128::from(dt_ms));
        let mut amount = full * per_ms;
        let mut power = full * rates.iter().map(|&(p, _)| u128::from(p)).sum::<u128>();
        if full < u128::from(dt_ms) {
            for (p, k) in rates {
                let remaining = budget - amount;
                let allowed = if pump {
                    remaining.div_ceil(k)
                } else {
                    remaining / k
                };
                let take = u128::from(p).min(allowed);
                power += take;
                amount += remaining.min(take * k);
            }
        }
        // A cheaper bank may have exhausted its port during the final
        // partial ms. The residue can still buy one unit on the next ms.
        if !pump && full + 1 < u128::from(dt_ms) && rates[0].0 > 0 && budget - amount >= rates[0].1
        {
            power += 1;
            amount += rates[0].1;
        }
        if amount != 0 {
            self.anchor_head = self.head;
            self.anchor_ticks = if pump { old + amount } else { old - amount };
        }
        if pump {
            out.drawn_mu = bounded(power)
        } else {
            out.delivered_mu = bounded(power)
        }
        out.stored_delta_mu = self.stored_mu() as i64 - (old / SCALE) as i64;
        out
    }
}
