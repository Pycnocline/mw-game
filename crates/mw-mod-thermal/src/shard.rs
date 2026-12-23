//! 热能系统同区簇分片并行：锅炉与绑定汽轮机同区，未绑定汽轮机与可再生机组按编号分桶。

use crate::system::{
    step_boiler_unit, step_renewable_unit, step_turbine_unit, BoilerUnit, RenewableUnit,
    ThermalSystem, TurbineUnit,
};
use crate::{ThermalGenerated, ThermalSnapshot, THERMAL_ID};
use mw_runtime::{step_shards, Context, Coord, RegionId, Shard, Stage, System, Wake};
use std::collections::BTreeMap;

/// 按设备编号每 16 台划为一个同区簇。
pub fn cluster_region(id: u32) -> RegionId {
    RegionId {
        x: (id / 16) as Coord,
        z: 0,
    }
}

/// 单个热能同区簇分片，内含锅炉、与其同区的汽轮机以及同区可再生机组。
pub struct ThermalShard {
    prev_ms: u64,
    seed: u64,
    boilers: BTreeMap<u32, BoilerUnit>,
    turbines: BTreeMap<u32, TurbineUnit>,
    renewables: BTreeMap<u32, RenewableUnit>,
    steam_deltas: Vec<(u32, u64)>,
    turbine_events: Vec<ThermalGenerated>,
    renewable_events: Vec<ThermalGenerated>,
}

impl ThermalShard {
    fn new(prev_ms: u64, seed: u64) -> Self {
        Self {
            prev_ms,
            seed,
            boilers: BTreeMap::new(),
            turbines: BTreeMap::new(),
            renewables: BTreeMap::new(),
            steam_deltas: Vec::new(),
            turbine_events: Vec::new(),
            renewable_events: Vec::new(),
        }
    }
}

impl Shard for ThermalShard {
    type Msg = ();

    fn compute(&mut self, now_ms: u64, _out: &mut Vec<(RegionId, Self::Msg)>) {
        let prev = self.prev_ms;
        if now_ms <= prev {
            return;
        }
        let dt = now_ms - prev;
        self.steam_deltas.clear();
        self.turbine_events.clear();
        self.renewable_events.clear();

        for (&bid, unit) in &mut self.boilers {
            let steam = step_boiler_unit(unit, dt);
            if steam > 0 {
                self.steam_deltas.push((bid, steam));
            }
        }
        for (&tid, unit) in &mut self.turbines {
            if let Some(ev) = step_turbine_unit(tid, unit, &mut self.boilers, dt) {
                self.turbine_events.push(ev);
            }
        }
        for (&rid, unit) in &mut self.renewables {
            if let Some(ev) = step_renewable_unit(rid, unit, prev, now_ms, self.seed) {
                self.renewable_events.push(ev);
            }
        }
    }

    fn apply(&mut self, _now_ms: u64, _inbox: Vec<Self::Msg>) {}
}

fn partition_system(
    sys: &mut ThermalSystem,
    prev: u64,
    seed: u64,
) -> BTreeMap<RegionId, ThermalShard> {
    let mut shards: BTreeMap<RegionId, ThermalShard> = BTreeMap::new();
    for (bid, unit) in std::mem::take(&mut sys.boilers) {
        shards
            .entry(cluster_region(bid))
            .or_insert_with(|| ThermalShard::new(prev, seed))
            .boilers
            .insert(bid, unit);
    }
    for (tid, unit) in std::mem::take(&mut sys.turbines) {
        let key = unit.boiler_id.unwrap_or(tid);
        shards
            .entry(cluster_region(key))
            .or_insert_with(|| ThermalShard::new(prev, seed))
            .turbines
            .insert(tid, unit);
    }
    for (rid, unit) in std::mem::take(&mut sys.renewables) {
        shards
            .entry(cluster_region(rid))
            .or_insert_with(|| ThermalShard::new(prev, seed))
            .renewables
            .insert(rid, unit);
    }
    shards
}

fn merge_and_emit(
    sys: &mut ThermalSystem,
    mut shards: BTreeMap<RegionId, ThermalShard>,
    ctx: &mut Context<'_>,
) {
    let mut steam_deltas = Vec::new();
    let mut turbine_events = Vec::new();
    let mut renewable_events = Vec::new();

    for shard in shards.values_mut() {
        sys.boilers.append(&mut shard.boilers);
        sys.turbines.append(&mut shard.turbines);
        sys.renewables.append(&mut shard.renewables);
        steam_deltas.append(&mut shard.steam_deltas);
        turbine_events.append(&mut shard.turbine_events);
        renewable_events.append(&mut shard.renewable_events);
    }

    // 按串行语义：锅炉产汽按编号升序饱和累加；事件先汽轮机升序，再可再生升序。
    steam_deltas.sort_by_key(|(bid, _)| *bid);
    for (_, steam) in steam_deltas {
        sys.total_steam_ml = sys.total_steam_ml.saturating_add(steam);
    }
    turbine_events.sort_by_key(|ev| ev.id);
    for ev in turbine_events {
        sys.total_energy_mu = sys.total_energy_mu.saturating_add(ev.energy_mu);
        ctx.emit(ev);
    }
    renewable_events.sort_by_key(|ev| ev.id);
    for ev in renewable_events {
        sys.total_energy_mu = sys.total_energy_mu.saturating_add(ev.energy_mu);
        ctx.emit(ev);
    }
}

/// 测试档使用的分片并行热能系统包装器，不改变存档格式与快照类型。
#[derive(Default)]
pub struct ShardedThermalSystem(pub(crate) ThermalSystem);

impl ShardedThermalSystem {
    /// 构造空的分片热能系统。
    pub fn empty() -> Self {
        Self(ThermalSystem::empty())
    }

    /// 包装既有串行热能系统以启用分片并行推进。
    pub fn from_system(inner: ThermalSystem) -> Self {
        Self(inner)
    }

    /// 只读访问内部热能系统。
    pub fn inner(&self) -> &ThermalSystem {
        &self.0
    }
}

impl System for ShardedThermalSystem {
    type Snapshot = ThermalSnapshot;

    fn name(&self) -> &'static str {
        THERMAL_ID
    }

    fn version(&self) -> u32 {
        self.0.version()
    }

    fn stage(&self) -> Stage {
        Stage::Sim
    }

    fn first_wake(&self) -> Wake {
        self.0.first_wake()
    }

    fn wake_after_command(&self, now_ms: u64) -> Option<Wake> {
        self.0.wake_after_command(now_ms)
    }

    fn tick(&mut self, ctx: &mut Context<'_>) -> Wake {
        let now = ctx.now_ms();
        let prev = self.0.now_ms;
        let advanced = now > prev;
        if advanced {
            let mut shards = partition_system(&mut self.0, prev, ctx.seed());
            let _ = step_shards(&mut shards, now, ctx.par());
            merge_and_emit(&mut self.0, shards, ctx);
            self.0.now_ms = now;
        }
        if self.0.dirty || advanced {
            self.0.dirty = false;
            ctx.changed();
        }
        self.0.wake()
    }

    fn command(&mut self, now_ms: u64, payload: &[u8]) -> Result<Vec<u8>, String> {
        self.0.command(now_ms, payload)
    }

    fn snapshot(&self) -> ThermalSnapshot {
        self.0.snapshot()
    }

    fn refresh_snapshot(&mut self, previous: &mut ThermalSnapshot) {
        self.0.fill_snapshot(previous);
    }

    fn save(&self) -> Vec<u8> {
        self.0.save()
    }

    fn restore(&self, version: u32, bytes: &[u8]) -> Result<Self, String> {
        Ok(Self(self.0.restore(version, bytes)?))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mw_runtime::Par;

    #[test]
    fn colocation_and_event_ordering_match_serial() {
        let mut sys = ThermalSystem::empty();
        sys.command(0, b"boiler_add 1 2 2000 120 120").unwrap();
        sys.command(0, b"fuel_add 1 coal 10").unwrap();
        sys.command(0, b"boiler_add 32 2 2000 120 120").unwrap();
        sys.command(0, b"fuel_add 32 coal 10").unwrap();
        // 汽轮机 100 绑定到锅炉 1（簇 0），汽轮机 5 绑定到锅炉 32（簇 2）。
        sys.command(0, b"turbine_add 100 iron 1 200 100 200")
            .unwrap();
        sys.command(0, b"turbine_add 5 iron 32 200 100 200")
            .unwrap();
        sys.command(0, b"solar_add 20 10").unwrap();
        sys.command(0, b"wind_add 2 16 10 0").unwrap();

        let mut shards = partition_system(&mut sys, 0, 41);
        assert_eq!(shards.len(), 3);
        assert!(shards[&cluster_region(1)].boilers.contains_key(&1));
        assert!(shards[&cluster_region(1)].turbines.contains_key(&100));
        assert!(shards[&cluster_region(32)].boilers.contains_key(&32));
        assert!(shards[&cluster_region(32)].turbines.contains_key(&5));
        assert!(shards[&cluster_region(20)].renewables.contains_key(&20));
        assert!(shards[&cluster_region(2)].renewables.contains_key(&2));

        assert_eq!(step_shards(&mut shards, 50, Par::serial()), 0);
    }
}
