use crate::{bounded, Ml, Mu, Units};
mod save;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BoilerSpec {
    pub rated_ml_s: u64,
    pub efficiency_pct: u64,
    pub heat_cap: u64,
    pub boxes: u32,
}
pub const SMALL_BOILER: BoilerSpec = BoilerSpec {
    rated_ml_s: 20,
    efficiency_pct: 50,
    heat_cap: 20,
    boxes: 1,
};
pub fn brick_boiler(boxes: u32) -> BoilerSpec {
    let boxes = boxes.clamp(2, 9);
    BoilerSpec {
        rated_ml_s: 60 * u64::from(boxes),
        efficiency_pct: 75,
        heat_cap: 40,
        boxes,
    }
}

// One half-nanoliter is one part in two billion of a milliliter.
const ML: u128 = 2_000_000_000;
const HOT: u32 = 1_000_000;
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Boiler {
    spec: BoilerSpec,
    heat_ppm: u32,
    steam: u64,
    credit: u64,
    saved: u64,
    warm_loss: u128,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BoilerIo {
    pub water_ml_s: u64,
    pub steam_room_ml: u64,
    pub steam_wanted_ml_s: u64,
    pub fuel_mheat: u64,
}
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BoilerOut {
    pub steam_ml: u64,
    pub water_used_ml: u64,
    pub fuel_used_mheat: u64,
    pub heat_ppm: u32,
}

impl Boiler {
    pub fn new(spec: BoilerSpec) -> Self {
        assert!(
            spec == SMALL_BOILER || spec == brick_boiler(spec.boxes),
            "unknown boiler preset"
        );
        Self {
            spec,
            heat_ppm: 0,
            steam: 0,
            credit: 0,
            saved: 0,
            warm_loss: 0,
        }
    }
    pub fn heat_permille(&self) -> u32 {
        self.heat_ppm / 1000
    }
    pub fn saved_by_throttle_mheat(&self) -> u64 {
        self.saved
    }
    pub fn lost_to_warmup_ml(&self) -> u64 {
        bounded(self.warm_loss / ML)
    }
    pub fn warm_loss_half_nl(&self) -> u128 {
        self.warm_loss
    }
    pub fn steam_half_nl(&self) -> u64 {
        self.steam
    }
    pub fn credit_half_nl(&self) -> u64 {
        self.credit
    }
    fn fuel_rate(&self) -> u64 {
        self.spec.heat_cap * u64::from(self.spec.boxes)
    }
    fn yield_per_mheat(&self) -> u64 {
        40_000 * self.spec.efficiency_pct
    }

    // Integral of rated * heat until it intersects the supply/withdrawal
    // ceiling. Each one-ms trapezoid is individually capped at that ceiling.
    fn warm(&self, ms: u64, flow: u64) -> u128 {
        let rate = self.spec.rated_ml_s;
        let start = u64::from(self.heat_ppm);
        let cutoff = flow * 1_000_000 / rate;
        let t = ms.min((cutoff.saturating_sub(start) + 5) / 10);
        let mut total = rate * t * (2 * start + 10 * t) + (ms - t) * flow * 2_000_000;
        // Cooling can leave the temperature 5 ppm below the last grid point.
        if start + ms * 10 > 1_000_000 && flow == rate {
            total -= rate * 5
        }
        u128::from(total)
    }

    fn warming(&mut self, dt: u64, flow: u64, room: u128, fuel: u64) -> (u64, u128, u64) {
        let rate = self.fuel_rate();
        let mut end = dt
            .min(u64::from(HOT - self.heat_ppm).div_ceil(10))
            .min(fuel.div_ceil(rate));
        if self.warm(end, flow) >= room {
            let mut lo = 1;
            while lo < end {
                let mid = lo + (end - lo) / 2;
                if self.warm(mid, flow) >= room {
                    end = mid
                } else {
                    lo = mid + 1
                }
            }
        }
        let before = self.warm(end - 1, flow);
        let final_ml = self.warm(end, flow) - before;
        let mut last = (fuel - (end - 1) * rate).min(rate);
        if final_ml > 0 {
            last = last.min(bounded(
                ((room - before) * u128::from(rate)).div_ceil(final_ml),
            ));
        }
        let amount = room.min(before + final_ml * u128::from(last) / u128::from(rate));
        let burnt = (end - 1) * rate + last;
        self.warm_loss = self
            .warm_loss
            .saturating_add(u128::from(burnt) * u128::from(self.yield_per_mheat()) - amount);
        self.heat_ppm = HOT.min(self.heat_ppm + 10 * end as u32);
        (end, amount, burnt)
    }

    pub fn advance(&mut self, mut dt_ms: u64, io: &BoilerIo) -> BoilerOut {
        let mut out = BoilerOut::default();
        let flow = io
            .water_ml_s
            .min(io.steam_wanted_ml_s)
            .min(self.spec.rated_ml_s);
        let mut room = (u128::from(io.steam_room_ml) * ML).saturating_sub(u128::from(self.steam));
        let mut produced = u128::from(self.steam);
        let mut fuel = io.fuel_mheat;
        if dt_ms > 0 && self.heat_ppm < HOT && room > 0 && flow > 0 && fuel > 0 {
            let (dt, amount, burnt) = self.warming(dt_ms, flow, room, fuel);
            produced += amount;
            room -= amount;
            fuel -= burnt;
            dt_ms -= dt;
        }
        if dt_ms > 0 && self.heat_ppm == HOT && room > 0 && flow > 0 {
            let per_ms = u128::from(flow) * 2_000_000;
            let unit = u128::from(self.yield_per_mheat());
            let available = u128::from(fuel) * unit + u128::from(self.credit);
            let amount = room.min(available).min(per_ms * u128::from(dt_ms));
            let dt = amount.div_ceil(per_ms) as u64;
            let burnt = amount
                .saturating_sub(u128::from(self.credit))
                .div_ceil(unit);
            self.credit = (u128::from(self.credit) + burnt * unit - amount) as u64;
            fuel -= burnt as u64;
            self.saved = self.saved.saturating_add(bounded(
                u128::from(dt) * u128::from(self.fuel_rate()) - burnt,
            ));
            produced += amount;
            room -= amount;
            dt_ms -= dt;
        }
        if dt_ms > 0 {
            if flow == 0 || room == 0 {
                self.saved = self
                    .saved
                    .saturating_add(self.fuel_rate().saturating_mul(dt_ms));
            }
            self.heat_ppm = self
                .heat_ppm
                .saturating_sub((dt_ms.min(200_000) * 5) as u32);
        }
        self.steam = (produced % ML) as u64;
        out.steam_ml = (produced / ML) as u64;
        out.water_used_ml = out.steam_ml;
        out.heat_ppm = self.heat_ppm;
        out.fuel_used_mheat = io.fuel_mheat - fuel;
        out
    }
}

/// A starter engine accepts up to 40 ml per second. Partial milliliters
/// already admitted remain available across pauses.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SteamEngine {
    pub(super) credit_mu: Mu,
}
impl SteamEngine {
    pub fn advance(&mut self, dt_ms: u64, load: Units, steam_ml: Ml) -> (Mu, Ml) {
        let energy = (dt_ms.saturating_mul(load.min(10)))
            .min(steam_ml.saturating_mul(250).saturating_add(self.credit_mu));
        let used = energy.saturating_sub(self.credit_mu).div_ceil(250);
        self.credit_mu =
            (u128::from(self.credit_mu) + u128::from(used) * 250 - u128::from(energy)) as u64;
        (energy, used)
    }
}
