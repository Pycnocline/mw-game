//! 流体田模块 `Shard` 分片并行与世界配置门控测试。

use mw_mod_fluidfield::{
    field_region, merge_ledgers, partition_ledger, FieldRecovered, FluidFieldModule,
    FluidFieldSnapshot, FluidFieldSystem, FLUIDFIELD_ID, RECOVER_MS,
};
use mw_runtime::profile::WorldProfile;
use mw_runtime::{
    step_shards, BuildError, Builder, Context, MemoryStore, Module, ModuleSet, Par, RawCmd, Stage,
    System, Wake, World, WorldConfig,
};
use mw_world::BlockPos;
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

const SEED: u64 = 29;

fn cfg(threads: usize) -> WorldConfig {
    WorldConfig {
        seed: SEED,
        tick_ms: 50,
        threads,
    }
}

fn cmd(op: u64, rev: u64, payload: &str) -> RawCmd {
    RawCmd {
        target: FLUIDFIELD_ID.into(),
        player: 1,
        op,
        expected_revision: rev,
        payload: payload.as_bytes().to_vec(),
    }
}

#[derive(Clone, Default)]
struct RecoveryObs(Arc<Mutex<Vec<FieldRecovered>>>);

impl System for RecoveryObs {
    type Snapshot = usize;
    fn name(&self) -> &'static str {
        "base:recovery_obs"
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
        for (_, ev) in ctx.events::<FieldRecovered>() {
            guard.push(ev.clone());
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

struct ObsMod(RecoveryObs);

impl Module for ObsMod {
    fn id(&self) -> &'static str {
        "base:recovery_obs"
    }
    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        b.system(self.0.clone())
    }
}

fn sample_lattice_wells() -> Vec<(BlockPos, String)> {
    let probe = FluidFieldSystem::new(SEED as i64, BTreeMap::new());
    let mut seen_fields = BTreeMap::new();
    for x in (-4096..=4096).step_by(64) {
        for z in (-4096..=4096).step_by(64) {
            let pos = BlockPos::new(x, 40, z);
            if let Some(f) = probe.field_at(pos) {
                seen_fields.entry(f.id).or_insert((pos, f.fluid));
                if seen_fields.len() >= 6 {
                    return seen_fields.into_values().collect();
                }
            }
        }
    }
    seen_fields.into_values().collect()
}

fn build_world(profile: Option<&WorldProfile>, threads: usize, obs: RecoveryObs) -> World {
    let mut set = ModuleSet::new();
    match profile {
        Some(p) => {
            set.add(FluidFieldModule::for_profile(p));
        }
        None => {
            set.add(FluidFieldModule);
        }
    }
    set.add(ObsMod(obs));
    set.build(cfg(threads)).unwrap()
}

fn run_lattice_scenario(
    profile: Option<&WorldProfile>,
    threads: usize,
    segments: &[u64],
) -> (u64, Vec<u8>, FluidFieldSnapshot, Vec<FieldRecovered>) {
    let wells = sample_lattice_wells();
    assert!(wells.len() >= 4, "种子应覆盖多个跨区流体田");

    let obs = RecoveryObs::default();
    let mut w = build_world(profile, threads, obs.clone());
    let mut rev = 0;
    for (idx, (pos, fluid)) in wells.iter().enumerate() {
        let payload = format!("draw {} {} {} {fluid} 250", pos.x, pos.y, pos.z);
        rev = w
            .submit(cmd((idx + 1) as u64, rev, &payload))
            .unwrap()
            .revision;
    }

    let mut store = MemoryStore::default();
    let half = segments.len() / 2;
    for &dt in &segments[..half] {
        w.advance(dt).unwrap();
    }
    w.save(&mut store).unwrap();

    // 读档继续推进，确认分片标志在 restore 后仍保持并产生一致字节。
    let mut w2 = build_world(profile, threads, obs.clone());
    let saved_obs = obs.0.lock().unwrap().clone();
    obs.0.lock().unwrap().clear();
    w2.load(&mut store).unwrap();
    for &dt in &segments[half..] {
        w2.advance(dt).unwrap();
    }

    let mut all_events = saved_obs;
    all_events.extend(obs.0.lock().unwrap().clone());
    let snap = w2.snapshot::<FluidFieldSnapshot>().unwrap().1.clone();
    let mut out_store = MemoryStore::default();
    w2.save(&mut out_store).unwrap();
    let bytes = format!("{:?}", out_store).into_bytes();
    (w2.digest(), bytes, snap, all_events)
}

#[test]
fn profile_gates_sharding_only_for_test() {
    let stable = FluidFieldModule::for_profile(&WorldProfile::stable());
    let test = FluidFieldModule::for_profile(&WorldProfile::test());
    assert!(!stable.is_sharded());
    assert!(test.is_sharded());
    assert!(!FluidFieldSystem::empty().is_sharded());
    assert!(FluidFieldSystem::empty().with_sharding(2).is_sharded());
}

#[test]
fn lattice_sharded_matches_serial_across_threads_and_restore() {
    let segments = [100, 17_000, RECOVER_MS, 250, RECOVER_MS + 13_000, 5_000];
    let (d_base, b_base, s_base, ev_base) = run_lattice_scenario(None, 1, &segments);
    let stable_profile = WorldProfile::stable();
    let test_profile = WorldProfile::test();

    let (d_stable, b_stable, s_stable, ev_stable) =
        run_lattice_scenario(Some(&stable_profile), 1, &segments);
    assert_eq!(
        (d_stable, b_stable, s_stable, ev_stable),
        (d_base, b_base.clone(), s_base.clone(), ev_base.clone())
    );
    assert!(!ev_base.is_empty(), "应至少触发一次恢复事件");
    assert!(
        ev_base.windows(2).all(|w| w[0].id <= w[1].id),
        "恢复事件应按田格坐标升序"
    );

    for threads in [1, 2, 4, 8] {
        let (dt, bt, st, evt) = run_lattice_scenario(Some(&test_profile), threads, &segments);
        assert_eq!(dt, d_base, "threads={threads} digest 不一致");
        assert_eq!(bt, b_base, "threads={threads} save 字节不一致");
        assert_eq!(st, s_base, "threads={threads} snapshot 不一致");
        assert_eq!(evt, ev_base, "threads={threads} 恢复事件序列不一致");
    }
}

#[test]
fn registered_fields_cross_profile_save_restore_and_direct_shard_step() {
    let stable = WorldProfile::stable();
    let test = WorldProfile::test();
    let mut w_serial = build_world(Some(&stable), 1, RecoveryObs::default());
    let mut rev = 0;
    for (op, text) in [
        (1, "field_add -10 -5 crude_oil 1000 500"),
        (2, "field_add 1 2 light_gas 1200 400"),
        (3, "field_add 20 -3 water 900 300"),
        (4, "draw -10 -5"),
        (5, "draw 1 2"),
        (6, "draw 20 -3"),
    ] {
        rev = w_serial.submit(cmd(op, rev, text)).unwrap().revision;
    }
    w_serial.advance(RECOVER_MS + 123).unwrap();

    let mut store = MemoryStore::default();
    w_serial.save(&mut store).unwrap();

    let mut w_sharded = build_world(Some(&test), 4, RecoveryObs::default());
    w_sharded.load(&mut store).unwrap();
    w_serial.advance(RECOVER_MS + 777).unwrap();
    w_sharded.advance(RECOVER_MS + 777).unwrap();
    assert_eq!(w_sharded.digest(), w_serial.digest());
    assert_eq!(
        w_sharded.snapshot::<FluidFieldSnapshot>().unwrap().1,
        w_serial.snapshot::<FluidFieldSnapshot>().unwrap().1
    );

    // 直接验证 partition_ledger -> step_shards -> merge_ledgers 链路。
    let mut ledger = mw_fluidfield::Ledger::new();
    let fields = [
        mw_fluidfield::Field {
            id: mw_mod_fluidfield::FieldId { x: -10, z: -5 },
            fluid: "crude_oil".into(),
            reserve: 1000,
            rate: 400,
        },
        mw_fluidfield::Field {
            id: mw_mod_fluidfield::FieldId { x: 10, z: 7 },
            fluid: "light_gas".into(),
            reserve: 1200,
            rate: 500,
        },
    ];
    for f in &fields {
        ledger.draw(f);
    }
    let mut shards = partition_ledger(&ledger, 2, RECOVER_MS);
    assert!(shards.contains_key(&field_region(fields[0].id, 2)));
    assert!(shards.contains_key(&field_region(fields[1].id, 2)));
    assert_eq!(step_shards(&mut shards, RECOVER_MS, Par::serial()), 0);
    let merged = merge_ledgers(&shards);
    ledger.advance(RECOVER_MS);
    assert_eq!(merged.to_bytes(), ledger.to_bytes());
}
