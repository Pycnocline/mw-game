//! 储能、抽水蓄能与输电运行时系统：充放调度、水头调峰、仪表计量与事件。

use crate::{codec, commands, GRIDSTORE_ID};
use mw_gridstore::Meter;
use mw_runtime::{Context, Stage, System, Wake};
use std::collections::BTreeMap;

pub(crate) use crate::model::{CabinetEntry, LineSpec, StationEntry};
pub use crate::model::{CabinetView, GridStoreDispatched, GridStoreSnapshot, StationView};

/// 管理储能柜、抽水蓄能电站、输电线路容量与电网仪表的运行时系统。
#[derive(Default)]
pub struct GridStoreSystem {
    pub(crate) now_ms: u64,
    pub(crate) total_charged_mu: u64,
    pub(crate) total_discharged_mu: u64,
    pub(crate) dirty: bool,
    pub(crate) cabinets: BTreeMap<u32, CabinetEntry>,
    pub(crate) stations: BTreeMap<u32, StationEntry>,
    pub(crate) lines: BTreeMap<u32, LineSpec>,
    pub(crate) meter: Meter,
}

impl GridStoreSystem {
    /// 构造空电网储能系统。
    pub fn empty() -> Self {
        Self::default()
    }

    pub(crate) fn has_active_flow(&self) -> bool {
        self.cabinets
            .values()
            .any(|c| c.charge_units > 0 || c.discharge_units > 0)
            || self
                .stations
                .values()
                .any(|s| !s.broken && s.head > 0 && (s.pump_supply > 0 || s.turbine_demand > 0))
    }

    fn wake(&self) -> Wake {
        if self.dirty || self.has_active_flow() {
            self.now_ms.checked_add(50).map_or(Wake::Idle, Wake::At)
        } else {
            Wake::Idle
        }
    }

    /// 原地重写快照，复用两张视图表的缓冲。结果与新建的完整快照逐字段相同。
    pub(crate) fn fill_snapshot(&self, out: &mut GridStoreSnapshot) {
        let mut total_stored_mu = 0u64;
        out.cabinets.clear();
        out.cabinets.extend(self.cabinets.iter().map(|(&id, e)| {
            let stored_mu = e.cabinet.stored_mu();
            total_stored_mu = total_stored_mu.saturating_add(stored_mu);
            CabinetView {
                id,
                tier: e.tier,
                port_cap: e.cabinet.port_cap(),
                stored_mu,
            }
        }));
        out.stations.clear();
        out.stations.extend(self.stations.iter().map(|(&id, e)| {
            let stored_mu = e.station.stored_mu();
            total_stored_mu = total_stored_mu.saturating_add(stored_mu);
            StationView {
                id,
                head: e.head,
                broken: e.broken,
                stored_mu,
                max_units: e.station.max_units(),
                round_trip_permille: e.station.round_trip_permille(),
            }
        }));
        out.now_ms = self.now_ms;
        out.cabinet_count = out.cabinets.len();
        out.pumped_count = out.stations.len();
        out.line_count = self.lines.len();
        out.total_stored_mu = total_stored_mu;
        out.total_charged_mu = self.total_charged_mu;
        out.total_discharged_mu = self.total_discharged_mu;
        out.line_capacity_sum = self.line_capacity_sum();
        out.meter_last_power = self.meter.last_power;
    }

    fn line_capacity_sum(&self) -> u64 {
        self.lines
            .values()
            .fold(0u64, |acc, l| acc.saturating_add(l.capacity))
    }
}

impl System for GridStoreSystem {
    type Snapshot = GridStoreSnapshot;

    fn name(&self) -> &'static str {
        GRIDSTORE_ID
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
        let dt = now.saturating_sub(self.now_ms);
        // 快照含 now_ms：dt > 0 必然改变快照；dt == 0 不改任何状态，只剩命令留下的脏标记。
        let advanced = dt > 0;
        if advanced {
            let mut tick_charged = 0u64;
            let mut tick_discharged = 0u64;
            let mut room = if self.lines.is_empty() {
                u64::MAX
            } else {
                self.line_capacity_sum()
            };
            for entry in self.cabinets.values_mut() {
                if entry.discharge_units > 0 {
                    let offer = entry.discharge_units.min(room).saturating_mul(dt);
                    let got = entry.cabinet.transfer(dt, offer, false);
                    room = room.saturating_sub(got.div_ceil(dt));
                    tick_discharged = tick_discharged.saturating_add(got);
                } else if entry.charge_units > 0 {
                    let offer = entry.charge_units.min(room).saturating_mul(dt);
                    let accepted = entry.cabinet.transfer(dt, offer, true);
                    room = room.saturating_sub(accepted.div_ceil(dt));
                    tick_charged = tick_charged.saturating_add(accepted);
                }
            }
            for entry in self.stations.values_mut() {
                let step = entry.station.advance(
                    dt,
                    entry.pump_supply.min(room),
                    entry.turbine_demand.min(room),
                );
                room = room
                    .saturating_sub(step.drawn_mu.saturating_add(step.delivered_mu).div_ceil(dt));
                tick_charged = tick_charged.saturating_add(step.drawn_mu);
                tick_discharged = tick_discharged.saturating_add(step.delivered_mu);
            }
            self.total_charged_mu = self.total_charged_mu.saturating_add(tick_charged);
            self.total_discharged_mu = self.total_discharged_mu.saturating_add(tick_discharged);
            let throughput = tick_charged.saturating_add(tick_discharged);
            let net_power = throughput / dt;
            // 用整数功率记录不足一时间片的末段，避免累计损失毫单位。
            self.meter
                .record(throughput % dt, net_power.saturating_add(1));
            self.meter.record(dt - throughput % dt, net_power);
            if throughput > 0 {
                ctx.emit(GridStoreDispatched {
                    now_ms: now,
                    charged_mu: tick_charged,
                    discharged_mu: tick_discharged,
                });
            }
            self.now_ms = now;
        }
        if self.dirty || advanced {
            self.dirty = false;
            ctx.changed();
        }
        self.wake()
    }

    fn command(&mut self, now_ms: u64, payload: &[u8]) -> Result<Vec<u8>, String> {
        let idle = !self.has_active_flow();
        let receipt = commands::exec_cmd(self, now_ms, payload)?;
        if idle {
            self.now_ms = self.now_ms.max(now_ms);
        }
        Ok(receipt)
    }

    fn snapshot(&self) -> GridStoreSnapshot {
        let mut out = GridStoreSnapshot::default();
        self.fill_snapshot(&mut out);
        out
    }

    fn refresh_snapshot(&mut self, previous: &mut GridStoreSnapshot) {
        self.fill_snapshot(previous);
    }

    fn save(&self) -> Vec<u8> {
        codec::save_state(self)
    }

    fn restore(&self, version: u32, bytes: &[u8]) -> Result<Self, String> {
        codec::restore_state(self.version(), version, bytes)
    }
}
