//! 热能模块 `Shard` 同区簇分片并行与世界配置门控测试。

use mw_mod_thermal::{
    cluster_region, ShardedThermalSystem, ThermalGenerated, ThermalModule, ThermalSnapshot,
    ThermalSystem, THERMAL_ID,
};
use mw_runtime::profile::WorldProfile;
use mw_runtime::{
    BuildError, Builder, Context, MemoryStore, Module, ModuleSet, RawCmd, RegionId, Stage, System,
    Wake, World, WorldConfig,
};
use std::sync::{Arc, Mutex};

fn cfg(threads: usize) -> WorldConfig {
    WorldConfig {
        seed: 41,
        tick_ms: 50,
        threads,
    }
}

fn cmd(op: u64, rev: u64, payload: &str) -> RawCmd {
    RawCmd {
        target: THERMAL_ID.into(),
        player: 1,
        op,
        expected_revision: rev,
        payload: payload.as_bytes().to_vec(),
    }
}

#[derive(Clone, Default)]
struct GenObs(Arc<Mutex<Vec<ThermalGenerated>>>);

impl System for GenObs {
    type Snapshot = usize;
    fn name(&self) -> &'static str {
        "base:thermal_shard_obs"
    }
    fn stage(&self) -> Stage {
        Stage::Snapshot
    }
    fn first_wake(&self) -> Wake {
        Wake::EveryTick
    }
    fn tick(&mut self, ctx: &mut Context<'_>) -> Wake {
        let mut guard = self.0.lock().unwrap();
        let mut any = false;
        for (_, ev) in ctx.events::<ThermalGenerated>() {
            guard.push(*ev);
            any = true;
        }
        drop(guard);
        if any {
            ctx.changed();
        }
        Wake::EveryTick
    }
    fn snapshot(&self) -> usize {
        self.0.lock().unwrap().len()
    }
    fn save(&self) -> Vec<u8> {
        vec![]
    }
    fn restore(&self, _: u32, _: &[u8]) -> Result<Self, String> {
        Ok(self.clone())
    }
}

struct ObsMod(GenObs);

impl Module for ObsMod {
    fn id(&self) -> &'static str {
        "base:thermal_shard_obs"
    }
    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        b.system(self.0.clone())
    }
}

fn build_world(profile: Option<&WorldProfile>, threads: usize, obs: GenObs) -> World {
    let mut set = ModuleSet::new();
    match profile {
        Some(p) => {
            set.add(ThermalModule::for_profile(p));
        }
        None => {
            set.add(ThermalModule);
        }
    }
    set.add(ObsMod(obs));
    set.build(cfg(threads)).unwrap()
}

fn run_scenario(
    profile: Option<&WorldProfile>,
    threads: usize,
    segments: &[u64],
) -> (u64, Vec<u8>, ThermalSnapshot, Vec<ThermalGenerated>) {
    let obs = GenObs::default();
    let mut w = build_world(profile, threads, obs.clone());
    // 刻意打乱编号与锅炉簇归属：汽轮机 100 绑锅炉 1，汽轮机 5 绑锅炉 33，两台汽轮机同绑锅炉 1。
    let cmds = [
        "boiler_add 1 3 4000 180 180",
        "fuel_add 1 coal 10",
        "boiler_add 33 2 3000 150 150",
        "fuel_add 33 charcoal 12",
        "turbine_add 100 iron 1 200 120 200",
        "turbine_add 200 steel 1 180 100 180",
        "turbine_add 5 iron 33 200 110 200",
        "turbine_add 20 iron none 200 100 200",
        "solar_add 40 20",
        "wind_add 2 16 10 0",
        "river_add 18 100 4",
        "generator_add 35 gas 50",
        "generator_fuel 35 fuel_gas 5",
    ];
    let mut rev = 0;
    for (idx, text) in cmds.iter().enumerate() {
        rev = w.submit(cmd((idx + 1) as u64, rev, text)).unwrap().revision;
    }

    let half = segments.len() / 2;
    for &dt in &segments[..half] {
        w.advance(dt).unwrap();
    }
    let mut store = MemoryStore::default();
    w.save(&mut store).unwrap();

    let saved_events = obs.0.lock().unwrap().clone();
    obs.0.lock().unwrap().clear();

    let mut w2 = build_world(profile, threads, obs.clone());
    w2.load(&mut store).unwrap();
    for &dt in &segments[half..] {
        w2.advance(dt).unwrap();
    }

    let mut all_events = saved_events;
    all_events.extend(obs.0.lock().unwrap().clone());
    let snap = w2.snapshot::<ThermalSnapshot>().unwrap().1.clone();
    let mut out_store = MemoryStore::default();
    w2.save(&mut out_store).unwrap();
    let bytes = format!("{:?}", out_store).into_bytes();
    (w2.digest(), bytes, snap, all_events)
}

#[test]
fn profile_gates_sharding_and_cluster_mapping() {
    assert!(!ThermalModule::for_profile(&WorldProfile::stable()).is_sharded());
    assert!(ThermalModule::for_profile(&WorldProfile::test()).is_sharded());
    assert_eq!(cluster_region(0), RegionId { x: 0, z: 0 });
    assert_eq!(cluster_region(15), RegionId { x: 0, z: 0 });
    assert_eq!(cluster_region(16), RegionId { x: 1, z: 0 });
    assert_eq!(cluster_region(33), RegionId { x: 2, z: 0 });
}

#[test]
fn sharded_thermal_matches_serial_across_threads_segments_and_restore() {
    let segments = [50, 17, 133, 500, 1_250, 77, 60_000, 120_000];
    let (d_base, b_base, s_base, ev_base) = run_scenario(None, 1, &segments);
    let stable = WorldProfile::stable();
    let test = WorldProfile::test();

    let (d_stable, b_stable, s_stable, ev_stable) = run_scenario(Some(&stable), 1, &segments);
    assert_eq!(
        (d_stable, b_stable, s_stable, ev_stable),
        (d_base, b_base.clone(), s_base.clone(), ev_base.clone())
    );
    assert!(ev_base.iter().any(|e| e.kind == 0), "应产出汽轮机事件");
    assert!(ev_base.iter().any(|e| e.kind == 1), "应产出光伏事件");
    assert!(ev_base.iter().any(|e| e.kind == 2), "应产出风电事件");
    assert!(ev_base.iter().any(|e| e.kind == 3), "应产出水轮事件");
    assert!(ev_base.iter().any(|e| e.kind == 4), "应产出燃料机组事件");

    for threads in [1, 2, 4, 8] {
        let (dt, bt, st, evt) = run_scenario(Some(&test), threads, &segments);
        assert_eq!(dt, d_base, "threads={threads} digest 不一致");
        assert_eq!(bt, b_base, "threads={threads} save 字节不一致");
        assert_eq!(st, s_base, "threads={threads} snapshot 不一致");
        assert_eq!(evt, ev_base, "threads={threads} 发电事件序列不一致");
    }
}

#[test]
fn cross_profile_save_restore_preserves_state() {
    let stable = WorldProfile::stable();
    let test = WorldProfile::test();
    let mut w_serial = build_world(Some(&stable), 1, GenObs::default());
    let mut rev = 0;
    for (op, text) in [
        (1, "boiler_add 1 2 2000 120 120"),
        (2, "fuel_add 1 coal 8"),
        (3, "turbine_add 10 iron 1 200 100 200"),
        (4, "solar_add 2 15"),
    ] {
        rev = w_serial.submit(cmd(op, rev, text)).unwrap().revision;
    }
    w_serial.advance(2_000).unwrap();

    let mut store = MemoryStore::default();
    w_serial.save(&mut store).unwrap();

    let mut w_sharded = build_world(Some(&test), 4, GenObs::default());
    w_sharded.load(&mut store).unwrap();
    w_serial.advance(5_000).unwrap();
    w_sharded.advance(5_000).unwrap();

    assert_eq!(w_sharded.digest(), w_serial.digest());
    assert_eq!(
        w_sharded.snapshot::<ThermalSnapshot>().unwrap().1,
        w_serial.snapshot::<ThermalSnapshot>().unwrap().1
    );

    let mut sys = ThermalSystem::empty();
    sys.command(0, b"boiler_add 1 1 500 20 20").unwrap();
    let saved = sys.save();
    let sharded = ShardedThermalSystem::empty().restore(1, &saved).unwrap();
    assert_eq!(sharded.save(), saved);
}
