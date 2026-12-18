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

impl ThermalSystem {
    /// 构造空热能系统。
    pub fn empty() -> Self {
        Self::default()
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.boilers.is_empty() && self.turbines.is_empty() && self.renewables.is_empty()
    }

    fn wake(&self) -> Wake {
        if !self.is_empty() || self.dirty {
            Wake::EveryTick
        } else {
            Wake::Idle
        }
    }

    fn step_boilers(&mut self, dt: u64) {
        for unit in self.boilers.values_mut() {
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
            self.total_steam_ml = self.total_steam_ml.saturating_add(out.steam_ml);
        }
    }

    fn step_turbines(&mut self, dt: u64, ctx: &mut Context<'_>) {
        for (&id, unit) in &mut self.turbines {
            if let Some(b) = unit.boiler_id.and_then(|bid| self.boilers.get_mut(&bid)) {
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
            if out.energy_mu > 0 {
                self.total_energy_mu = self.total_energy_mu.saturating_add(out.energy_mu);
                ctx.emit(ThermalGenerated {
                    kind: 0,
                    id,
                    energy_mu: out.energy_mu,
                });
            }
        }
    }

    fn step_renewables(&mut self, prev: u64, now: u64, ctx: &mut Context<'_>) {
        let dt = now - prev;
        let seed = ctx.seed();
        for (&id, unit) in &mut self.renewables {
            let (kind, energy_mu) = match unit {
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
                    let cu = wind_output_cu(
                        *rated_units,
                        *height,
                        *solid_in_sphere,
                        wind_at(seed, prev),
                    );
                    let total = u128::from(*wind_rem) + u128::from(cu) * u128::from(dt);
                    *wind_rem = (total % 100) as u64;
                    (2, u64::try_from(total / 100).unwrap_or(u64::MAX))
                }
            };
            if energy_mu > 0 {
                self.total_energy_mu = self.total_energy_mu.saturating_add(energy_mu);
                ctx.emit(ThermalGenerated {
                    kind,
                    id,
                    energy_mu,
                });
            }
        }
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
        Wake::Idle
    }

    fn tick(&mut self, ctx: &mut Context<'_>) -> Wake {
        let before = self.snapshot();
        let now = ctx.now_ms();
        let prev = self.now_ms;
        if now > prev {
            let dt = now - prev;
            self.step_boilers(dt);
            self.step_turbines(dt, ctx);
            self.step_renewables(prev, now, ctx);
            self.now_ms = now;
        }
        if self.dirty || self.snapshot() != before {
            self.dirty = false;
            ctx.changed();
        }
        self.wake()
    }

    fn command(&mut self, now_ms: u64, payload: &[u8]) -> Result<Vec<u8>, String> {
        commands::exec_cmd(self, now_ms, payload)
    }

    fn snapshot(&self) -> ThermalSnapshot {
        let mut total_fuel_mheat = 0u64;
        let boilers: Vec<BoilerView> = self
            .boilers
            .iter()
            .map(|(&id, u)| {
                total_fuel_mheat = total_fuel_mheat.saturating_add(u.fuel_mheat);
                BoilerView {
                    id,
                    boxes: u.boxes,
                    heat_permille: u.boiler.heat_permille(),
                    steam_ml: u.steam_ml,
                    fuel_mheat: u.fuel_mheat,
                }
            })
            .collect();
        let turbines: Vec<TurbineView> = self
            .turbines
            .iter()
            .map(|(&id, u)| TurbineView {
                id,
                boiler_id: u.boiler_id,
                steam_tank_ml: u.steam_tank_ml,
                run_ms: u.turbine.run_ms(),
                worn: u.turbine.worn(),
                last_limit: u.last_limit,
            })
            .collect();
        ThermalSnapshot {
            now_ms: self.now_ms,
            boiler_count: boilers.len(),
            turbine_count: turbines.len(),
            renewable_count: self.renewables.len(),
            total_steam_ml: self.total_steam_ml,
            total_fuel_mheat,
            total_energy_mu: self.total_energy_mu,
            boilers,
            turbines,
        }
    }

    fn save(&self) -> Vec<u8> {
        codec::save_state(self)
    }

    fn restore(&self, version: u32, bytes: &[u8]) -> Result<Self, String> {
        codec::restore_state(self.version(), version, bytes)
    }
}
