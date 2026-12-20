//! 环境与生物改由 `mw-mod-environment`、`mw-mod-actors` 独占后的宿主验收：
//! 分段推进不变、存档与旧版逐字节兼容、生物与独立推导的参照一致、旧档生物读入。

use mw_play::{
    PackConfig, VoxelGame, ACTORS_DOMAIN, ACTOR_CLOCK_DOMAIN, ACTOR_NAMES_DOMAIN, WANDERER_KIND,
};
use mw_player::FrameInput;
use mw_runtime::{
    ActorBook, ActorPose, ActorSpec, Handle, Registry, RegistryBuilder, Residency, StateStore,
    Writer, ACTOR_KIND,
};
use mw_save::DirStore;
use mw_stream::StreamConfig;
use mw_world::environment::{Environment, TimeOfDay, WeatherRegistry, DEFAULT_DAY_MS};
use std::collections::BTreeMap;
use std::path::PathBuf;

fn cfg() -> StreamConfig {
    StreamConfig {
        radius_h: 1,
        radius_v: 1,
        threads: 1,
        ..StreamConfig::default()
    }
}

fn dir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("mw-play-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    d
}

fn frames(g: &mut VoxelGame, n: usize, dt: f32) {
    for _ in 0..n {
        g.frame(&FrameInput::default(), dt);
    }
}

#[test]
fn environment_advance_is_invariant_to_how_the_time_is_split() {
    // 总共 3000 秒，跨过多个昼夜与天气窗口。
    let splits: [(usize, f32); 4] = [(1, 3000.0), (30, 100.0), (3000, 1.0), (96, 31.25)];
    let views: Vec<_> = splits
        .iter()
        .map(|&(n, dt)| {
            let mut g = VoxelGame::new(7, cfg()).unwrap();
            frames(&mut g, n, dt);
            assert_eq!(g.global_time_ms(), 3_000_000);
            g.environment_view()
        })
        .collect();
    assert!(views.windows(2).all(|w| w[0] == w[1]), "{views:?}");
    assert_eq!(views[0].sim_ms, 3_000_000);
}

#[test]
fn environment_saves_the_same_bytes_as_the_legacy_calls_and_drops_the_freeze() {
    let d = dir("env-bytes");
    let seed = 2026;
    let mut g = VoxelGame::open(Some(d.clone()), seed, cfg()).unwrap();
    frames(&mut g, 50, 20.0);
    g.set_time_of_day(TimeOfDay::Night);
    g.set_time_hours(22.5);
    g.set_weather("rain").unwrap();
    g.set_time_frozen(true);
    frames(&mut g, 20, 20.0);
    let total_ms = g.global_time_ms();
    g.save().unwrap();
    let registry = g.registry_arc();
    drop(g);

    // 独立推导：直接用 `mw_world::environment` 重放同样的操作。
    let weather = WeatherRegistry::new();
    let mut env = Environment::new(DEFAULT_DAY_MS).unwrap();
    env.set_time_of_day(TimeOfDay::Day.phase_ms(DEFAULT_DAY_MS));
    let seed = seed as u64;
    for i in 1..=50u64 {
        env.advance_to(i * 20_000, seed, &weather);
    }
    env.set_time_of_day(TimeOfDay::Night.phase_ms(DEFAULT_DAY_MS));
    env.set_time_of_day((22.5 / 24.0 * DEFAULT_DAY_MS as f64).round() as u64);
    env.set_weather("base:rain", &weather).unwrap();
    let frozen_phase = env.phase_ms();
    for i in 51..=70u64 {
        env.advance_to(i * 20_000, seed, &weather);
        env.set_time_of_day(frozen_phase);
    }
    assert_eq!(total_ms, 70 * 20_000);
    let mut store = DirStore::open(&d, &*registry).unwrap();
    let bytes = store.read_state("environment").unwrap().unwrap();
    assert_eq!(bytes, env.to_bytes(), "environment v1 与旧调用逐字节相同");

    let g = VoxelGame::open(Some(d.clone()), seed as i64, cfg()).unwrap();
    assert!(!g.time_frozen(), "冻结标志不入档");
    assert_eq!(g.environment_view().sim_ms, total_ms);
    drop(g);
    let _ = std::fs::remove_dir_all(d);
}

fn wanderer(g: &VoxelGame) -> Handle {
    g.actor_kind_table().handle(WANDERER_KIND).unwrap()
}

fn actor_registry(names: Vec<String>) -> Registry {
    let mut b = RegistryBuilder::default();
    b.kind(ACTOR_KIND);
    b.ids(ACTOR_KIND, names).unwrap();
    b.freeze().unwrap()
}

#[test]
fn passive_actors_match_an_independent_reference_at_any_frame_split() {
    let seed = 2026u64;
    let mut final_poses = Vec::new();
    for (n, dt) in [
        (1usize, 5.0f32),
        (320, 1.0 / 64.0),
        (80, 1.0 / 16.0),
        (10, 0.5),
    ] {
        let mut g = VoxelGame::new(seed as i64, cfg()).unwrap();
        frames(&mut g, 4, 0.0);
        let spawned_at = g.actor_sim_ms();
        let id = g.spawn_passive_actor([8_000, 70_000, 8_000], Residency::Persistent);
        frames(&mut g, n, dt);
        let now = g.actor_sim_ms();
        assert_eq!(now, spawned_at + 5_000, "{n}×{dt}");
        // 独立推导：直接用运行内核的台账，从同一时刻一次走完。
        let mut book = ActorBook::new();
        let pose = ActorPose {
            pos_mm: [8_000, 70_000, 8_000],
            vel_mm_s: [0; 3],
            yaw_mdeg: 0,
        };
        let kind = wanderer(&g);
        let specs = BTreeMap::from([(kind, mw_play::WANDERER_SPEC)]);
        let rid = book.spawn(kind, mw_play::WANDERER_SPEC, pose, spawned_at);
        book.step_passive(spawned_at, 5_000, seed, &specs);
        assert_eq!(rid, id);
        assert_eq!(g.actor_record(id), book.get(rid).copied(), "{n}×{dt}");
        final_poses.push(g.actor_record(id).unwrap().pose);
    }
    assert!(final_poses.windows(2).all(|w| w[0] == w[1]));
    assert_ne!(
        final_poses[0].pos_mm,
        [8_000, 70_000, 8_000],
        "游走者真的动了"
    );
}

#[test]
fn actor_domains_keep_the_three_legacy_domains_byte_for_byte() {
    let d = dir("actors-bytes");
    // 只留底座：战斗包会按已载入区块与光照刷怪，刷出的时刻随后台载入快慢而变，
    // 台账里就多出不在参照里的生物。
    let mut g = VoxelGame::open_with_packs(
        &Default::default(),
        Some(d.clone()),
        5,
        cfg(),
        Default::default(),
        PackConfig::sandbox_only(),
    )
    .unwrap();
    frames(&mut g, 3, 0.0);
    let t0 = g.actor_sim_ms();
    g.spawn_passive_actor([1_000, 70_000, 1_000], Residency::Persistent);
    g.spawn_passive_actor([2_000, 70_000, 2_000], Residency::Ephemeral);
    frames(&mut g, 40, 0.125);
    let clock = g.actor_sim_ms();
    assert_eq!(clock, t0 + 5_000);
    let names = mw_play::encode_actor_names(g.actor_kind_table());
    let kind = wanderer(&g);
    g.save().unwrap();
    let registry = g.registry_arc();
    drop(g);

    let mut book = ActorBook::new();
    for (x, residency) in [
        (1_000, Residency::Persistent),
        (2_000, Residency::Ephemeral),
    ] {
        let pose = ActorPose {
            pos_mm: [x, 70_000, x],
            vel_mm_s: [0; 3],
            yaw_mdeg: 0,
        };
        let spec = ActorSpec {
            residency,
            ..mw_play::WANDERER_SPEC
        };
        book.spawn(kind, spec, pose, t0);
    }
    let specs = BTreeMap::from([(kind, mw_play::WANDERER_SPEC)]);
    book.step_passive(t0, 5_000, 5, &specs);
    let mut book_bytes = Writer::new();
    book.encode(&mut book_bytes);
    let mut clock_bytes = Writer::new();
    clock_bytes.u32(1).u64(clock);

    let mut store = DirStore::open(&d, &*registry).unwrap();
    let read = |s: &mut DirStore, k: &str| s.read_state(k).unwrap().unwrap();
    assert_eq!(read(&mut store, ACTOR_NAMES_DOMAIN), names);
    assert_eq!(read(&mut store, ACTOR_CLOCK_DOMAIN), clock_bytes.finish());
    assert_eq!(read(&mut store, ACTORS_DOMAIN), book_bytes.finish());
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_legacy_actor_save_is_read_with_its_names_clock_and_records() {
    let d = dir("actors-legacy");
    let (names, registry, kind) = {
        let g = VoxelGame::open(Some(d.clone()), 5, cfg()).unwrap();
        let names = g.actor_kind_table().names().to_vec();
        (names, g.registry_arc(), wanderer(&g))
    };
    // 旧版写法：按名称表编号写台账、名称表与时钟三个域。
    let mut book = ActorBook::new();
    let pose = ActorPose {
        pos_mm: [3_000, 70_000, 3_000],
        vel_mm_s: [0; 3],
        yaw_mdeg: 90_000,
    };
    let id = book.spawn(kind, mw_play::WANDERER_SPEC, pose, 0);
    {
        let mut store = DirStore::open(&d, &*registry).unwrap();
        mw_runtime::actors_save::save_to_store(
            &mut store,
            &actor_registry(names.clone()),
            &book,
            123_456,
        )
        .unwrap();
    }
    let g = VoxelGame::open(Some(d.clone()), 5, cfg()).unwrap();
    assert_eq!(g.actor_kind_table().names(), names.as_slice());
    assert_eq!(g.actor_kind_table().name(kind), Some(WANDERER_KIND));
    assert_eq!(g.active_actor_count() + g.parked_actor_count(), 1);
    assert!(g.actor_sim_ms() >= 123_456);
    if let Some(rec) = g.actor_record(id) {
        assert_eq!(rec.pose, pose);
    }
    drop(g);
    let _ = std::fs::remove_dir_all(d);
}
