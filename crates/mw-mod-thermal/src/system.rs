//! 热能与可再生发电运行时系统：锅炉产汽、汽轮机发电与磨损、风光可再生积分。

use crate::{codec, commands, THERMAL_ID};
use mw_runtime::{Context, Stage, System, Wake};
use mw_thermal::{raining_at, solar_energy_mu, wind_at, wind_output_cu, BoilerIo, TurbineIo};
use std::collections::BTreeMap;

pub(crate) use crate::model::{BoilerUnit, RenewableUnit, TurbineUnit};
pub use crate::model::{BoilerView, ThermalGenerated, ThermalSnapshot, TurbineView};

/// 管理锅炉、汽轮机与风光可再生发电机的运行时系统。
#[derive(Default)]
pub struct ThermalSystem {
    pub(crate) now_ms: u64,
    pub(crate) total_steam_ml: u64,
    pub(crate) total_energy_mu: u64,
    pub(crate) dirty: bool,
    pub(crate) boilers: BTreeMap<u32, BoilerUnit>,
    pub(crate) turbines: BTreeMap<u32, TurbineUnit>,
    pub(crate) renewables: BTreeMap<u32, RenewableUnit>,
}

pub(crate) fn step_boiler_unit(unit: &mut BoilerUnit, dt: u64) -> u64 {
    let room = unit.steam_cap_ml.saturating_sub(unit.steam_ml);
    let out = unit.boiler.advance(
        dt,
        &BoilerIo {
            water_ml_s: unit.water_ml_s,
            steam_room_ml: room,
            steam_wanted_ml_s: unit.steam_wanted_ml_s,
            fuel_mheat: unit.fuel_mheat,
        },
    );
    unit.steam_ml = unit.steam_ml.saturating_add(out.steam_ml);
    unit.fuel_mheat = unit.fuel_mheat.saturating_sub(out.fuel_used_mheat);
    out.steam_ml
}

pub(crate) fn step_turbine_unit(
    id: u32,
    unit: &mut TurbineUnit,
    boilers: &mut BTreeMap<u32, BoilerUnit>,
    dt: u64,
) -> Option<ThermalGenerated> {
    if let Some(b) = unit.boiler_id.and_then(|bid| boilers.get_mut(&bid)) {
        unit.steam_tank_ml = unit.steam_tank_ml.saturating_add(b.steam_ml);
        b.steam_ml = 0;
    }
    let out = unit.turbine.advance(
        dt,
        &TurbineIo {
            valve_ml_s: unit.valve_ml_s,
            steam_in_tank_ml: unit.steam_tank_ml,
            upstream_ml_s: 0,
            load_units_s: unit.load_units_s,
            port_cap: unit.port_cap,
            water_room_ml: 1_000_000_000,
        },
    );
    unit.steam_tank_ml = out.steam_left_ml;
    unit.last_limit = out.limit;
    (out.energy_mu > 0).then_some(ThermalGenerated {
        kind: 0,
        id,
        energy_mu: out.energy_mu,
    })
}

pub(crate) fn step_renewable_unit(
    id: u32,
    unit: &mut RenewableUnit,
    prev: u64,
    now: u64,
    seed: u64,
) -> Option<ThermalGenerated> {
    let dt = now - prev;
    let (kind, energy_mu) = match unit {
        RenewableUnit::River {
            per_cell,
            flow,
            carry,
        } => {
            let cu = mw_thermal::water_output_cu(*per_cell, *flow);
            let total = u128::from(*carry) + u128::from(cu) * u128::from(dt);
            *carry = (total % 100) as u64;
            (3, u64::try_from(total / 100).unwrap_or(u64::MAX))
        }
        RenewableUnit::Fuel { machine, load } => (4, machine.advance(dt, *load).0),
        RenewableUnit::Solar { peak_units } => (
            1,
            solar_energy_mu(*peak_units, prev, now, raining_at(seed, prev)),
        ),
        RenewableUnit::Wind {
            rated_units,
            height,
            solid_in_sphere,
            wind_rem,
        } => {
            let cu = wind_output_cu(*rated_units, *height, *solid_in_sphere, wind_at(seed, prev));
            let total = u128::from(*wind_rem) + u128::from(cu) * u128::from(dt);
            *wind_rem = (total % 100) as u64;
            (2, u64::try_from(total / 100).unwrap_or(u64::MAX))
        }
    };
    (energy_mu > 0).then_some(ThermalGenerated {
        kind,
        id,
        energy_mu,
    })
}

impl ThermalSystem {
    /// 构造空热能系统。
    pub fn empty() -> Self {
        Self::default()
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.boilers.is_empty() && self.turbines.is_empty() && self.renewables.is_empty()
    }

    pub(crate) fn wake(&self) -> Wake {
        if !self.is_empty() || self.dirty {
            // 采用固定的 50 毫秒热力结算周期，不随外部更新频率改变锅炉与汽轮机边界。
            self.now_ms.checked_add(50).map_or(Wake::Idle, Wake::At)
        } else {
            Wake::Idle
        }
    }

    fn step_boilers(&mut self, dt: u64) {
        for unit in self.boilers.values_mut() {
            let steam = step_boiler_unit(unit, dt);
            self.total_steam_ml = self.total_steam_ml.saturating_add(steam);
        }
    }

    fn step_turbines(&mut self, dt: u64, ctx: &mut Context<'_>) {
        for (&id, unit) in &mut self.turbines {
            if let Some(ev) = step_turbine_unit(id, unit, &mut self.boilers, dt) {
                self.total_energy_mu = self.total_energy_mu.saturating_add(ev.energy_mu);
                ctx.emit(ev);
            }
        }
    }

    fn step_renewables(&mut self, prev: u64, now: u64, ctx: &mut Context<'_>) {
        let seed = ctx.seed();
        for (&id, unit) in &mut self.renewables {
            if let Some(ev) = step_renewable_unit(id, unit, prev, now, seed) {
                self.total_energy_mu = self.total_energy_mu.saturating_add(ev.energy_mu);
                ctx.emit(ev);
            }
        }
    }

    pub(crate) fn fill_snapshot(&self, out: &mut ThermalSnapshot) {
        let mut total_fuel_mheat = 0u64;
        let mut renewable_count = 0;
        for unit in self.renewables.values() {
            if let RenewableUnit::Fuel { machine, .. } = unit {
                total_fuel_mheat = total_fuel_mheat.saturating_add(machine.heat_milli());
            } else {
                renewable_count += 1;
            }
        }
        out.boilers.clear();
        out.boilers.extend(self.boilers.iter().map(|(&id, u)| {
            total_fuel_mheat = total_fuel_mheat.saturating_add(u.fuel_mheat);
            BoilerView {
                id,
                boxes: u.boxes,
                heat_permille: u.boiler.heat_permille(),
                steam_ml: u.steam_ml,
                fuel_mheat: u.fuel_mheat,
            }
        }));
        out.turbines.clear();
        out.turbines
            .extend(self.turbines.iter().map(|(&id, u)| TurbineView {
                id,
                boiler_id: u.boiler_id,
                steam_tank_ml: u.steam_tank_ml,
                run_ms: u.turbine.run_ms(),
                worn: u.turbine.worn(),
                last_limit: u.last_limit,
            }));
        out.now_ms = self.now_ms;
        out.boiler_count = out.boilers.len();
        out.turbine_count = out.turbines.len();
        out.renewable_count = renewable_count;
        out.total_steam_ml = self.total_steam_ml;
        out.total_fuel_mheat = total_fuel_mheat;
        out.total_energy_mu = self.total_energy_mu;
    }
}

impl System for ThermalSystem {
    type Snapshot = ThermalSnapshot;

    fn name(&self) -> &'static str {
        THERMAL_ID
    }

    fn stage(&self) -> Stage {
        Stage::Sim
    }

    fn first_wake(&self) -> Wake {
        self.wake()
    }
    fn wake_after_command(&self, _: u64) -> Option<Wake> {
        Some(self.wake())
    }

    fn tick(&mut self, ctx: &mut Context<'_>) -> Wake {
        let now = ctx.now_ms();
        let prev = self.now_ms;
        // 快照含 now_ms：推进时间必然改变快照；不推进时不改任何状态，只剩命令留下的脏标记。
        let advanced = now > prev;
        if advanced {
            let dt = now - prev;
            self.step_boilers(dt);
            self.step_turbines(dt, ctx);
            self.step_renewables(prev, now, ctx);
            self.now_ms = now;
        }
        if self.dirty || advanced {
            self.dirty = false;
            ctx.changed();
        }
        self.wake()
    }

    fn command(&mut self, now_ms: u64, payload: &[u8]) -> Result<Vec<u8>, String> {
        let first = self.is_empty();
        let receipt = commands::exec_cmd(self, now_ms, payload)?;
        if first {
            self.now_ms = now_ms;
        }
        Ok(receipt)
    }

    fn snapshot(&self) -> ThermalSnapshot {
        let mut out = ThermalSnapshot::default();
        self.fill_snapshot(&mut out);
        out
    }

    fn refresh_snapshot(&mut self, previous: &mut ThermalSnapshot) {
        self.fill_snapshot(previous);
    }

    fn save(&self) -> Vec<u8> {
        codec::save_state(self)
    }

    fn restore(&self, version: u32, bytes: &[u8]) -> Result<Self, String> {
        codec::restore_state(self.version(), version, bytes)
    }
}
