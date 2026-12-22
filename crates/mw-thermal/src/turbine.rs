//! Internal volume ticks are 1/1000 ml. One tick at efficiency e (per mille)
//! yields e/2000 milliunits. Preserve both ledgers across all observations.
mod save;
use crate::{
    bounded, efficiency_permille, Ml, Mu, Rotor, SuperheatSpec, Units, GRAND_ROTOR, ROTORS,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TurbineIo {
    pub valve_ml_s: u64,
    pub steam_in_tank_ml: u64,
    pub upstream_ml_s: u64,
    pub load_units_s: u64,
    pub port_cap: Units,
    pub water_room_ml: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TurbineLimit {
    None,
    Load,
    PortCap,
    Steam,
    CondensateFull,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TurbineOut {
    pub energy_mu: Mu,
    pub steam_used_ml: Ml,
    pub water_out_ml: Ml,
    /// Whole tank stock after upstream delivery and withdrawal. Pass this
    /// back on the next call. Fractions remain inside the device.
    pub steam_left_ml: Ml,
    pub limit: TurbineLimit,
    pub worn: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Turbine {
    rotor: Rotor,
    run_ms: u64,
    energy_x2000: u64,
    inlet: u64,
    steam: u64,
    water: u64,
    /// Reserved data for a later route. Does not affect current output.
    pub superheat: Option<SuperheatSpec>,
}

#[derive(Clone, Copy)]
struct Draw {
    flow: u128,
    eff: u128,
    ceiling: u128,
    credit: u128,
}
impl Draw {
    fn at(&self, dt: u64) -> u128 {
        if self.flow * self.eff <= self.ceiling * 2000 {
            return self.flow * u128::from(dt);
        }
        let cap = self.ceiling * u128::from(dt) * 2000;
        (self.flow * u128::from(dt)).min(cap.saturating_sub(self.credit).div_ceil(self.eff))
    }
}

// First integer instant satisfying a monotone condition. Callers already
// established that the upper endpoint satisfies it.
fn first(mut end: u64, test: impl Fn(u64) -> bool) -> u64 {
    let mut start = 1;
    while start < end {
        let mid = start + (end - start) / 2;
        if test(mid) {
            end = mid
        } else {
            start = mid + 1
        }
    }
    start
}

impl Turbine {
    pub fn new(rotor: Rotor) -> Self {
        assert!(
            rotor == GRAND_ROTOR || ROTORS.contains(&rotor),
            "unknown rotor preset"
        );
        Self {
            rotor,
            run_ms: 0,
            energy_x2000: 0,
            inlet: 0,
            steam: 0,
            water: 0,
            superheat: None,
        }
    }
    pub fn swap_rotor(&mut self, new: Rotor) {
        assert!(ROTORS.contains(&new), "unknown rotor preset");
        self.rotor = new;
        self.run_ms = 0;
    }
    /// 现在装着的叶轮。
    pub fn rotor(&self) -> Rotor {
        self.rotor
    }
    pub fn run_ms(&self) -> u64 {
        self.run_ms
    }
    pub fn worn(&self) -> bool {
        self.run_ms >= self.rotor.life_s * 1000
    }
    pub fn wear_warning(&self) -> bool {
        !self.worn() && self.rotor.life_s * 1000 - self.run_ms <= 3_600_000
    }

    pub fn advance(&mut self, mut dt_ms: u64, io: &TurbineIo) -> TurbineOut {
        let mut tank = u128::from(io.steam_in_tank_ml) * 1000 + u128::from(self.inlet);
        let up = u128::from(io.upstream_ml_s);
        let valve = io.valve_ml_s.min(self.rotor.best_ml_s * 3 / 2);
        let ceiling = io.load_units_s.min(io.port_cap).min(valve);
        let mut water = u128::from(self.water);
        let mut steam = u128::from(self.steam);
        let mut energy = 0;
        let mut limit = TurbineLimit::None;
        let room = u128::from(io.water_room_ml) * 10_000;
        while dt_ms > 0 {
            let flow = if tank == 0 {
                valve.min(io.upstream_ml_s)
            } else {
                valve
            };
            if water >= room {
                limit = TurbineLimit::CondensateFull;
                break;
            }
            if flow == 0 {
                limit = TurbineLimit::Steam;
                break;
            }
            if ceiling == 0 {
                limit = if io.port_cap == 0 {
                    TurbineLimit::PortCap
                } else {
                    TurbineLimit::Load
                };
                break;
            }
            let eff = efficiency_permille(&self.rotor, flow, self.worn());
            let draw = Draw {
                flow: flow.into(),
                eff: eff.into(),
                ceiling: ceiling.into(),
                credit: self.energy_x2000.into(),
            };
            let mut dt = dt_ms;
            if !self.worn() {
                dt = dt.min(self.rotor.life_s * 1000 - self.run_ms)
            }
            let max_water = (room - water).div_ceil(9);
            if draw.at(dt) >= max_water {
                dt = first(dt, |t| draw.at(t) >= max_water)
            }
            let stock = |t: u64| tank.saturating_add(up * u128::from(t));
            if tank > 0 && draw.at(dt) >= stock(dt) {
                dt = first(dt, |t| draw.at(t) >= stock(t));
            } else if tank == 0 && io.upstream_ml_s < valve && draw.at(dt) < stock(dt) {
                dt = first(dt, |t| draw.at(t) < stock(t));
            }
            let required = draw.at(dt);
            let take = required.min(max_water).min(stock(dt));
            tank = stock(dt) - take;
            steam += take;
            water += take * 9;
            let available = take * draw.eff + draw.credit;
            let output = (u128::from(dt) * draw.ceiling).min(available / 2000);
            self.energy_x2000 = (available - output * 2000) as u64;
            energy += output;
            self.run_ms = self.run_ms.saturating_add(dt);
            dt_ms -= dt;
            limit = if water >= room {
                TurbineLimit::CondensateFull
            } else if take < required || flow < valve {
                TurbineLimit::Steam
            } else if flow * eff > ceiling * 2000 {
                if io.port_cap < io.load_units_s {
                    TurbineLimit::PortCap
                } else {
                    TurbineLimit::Load
                }
            } else {
                TurbineLimit::None
            };
        }
        tank = tank.saturating_add(up * u128::from(dt_ms));
        self.inlet = (tank % 1000) as u64;
        self.water = (water % 10_000) as u64;
        self.steam = (steam % 1000) as u64;
        TurbineOut {
            energy_mu: bounded(energy),
            steam_used_ml: bounded(steam / 1000),
            water_out_ml: bounded(water / 10_000),
            steam_left_ml: bounded(tank / 1000),
            limit,
            worn: self.worn(),
        }
    }
}
