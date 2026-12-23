//! 环境、生物经域包推进：字节与旧实现相同、命令走域、不同步长结果一致、睡眠接线刷新同步帧。
use super::domain::run_actors;
use super::*;
use crate::authority::srv_cmd::ServerTimeOp;
use mw_mod_actors::ActorsRead;
use mw_mod_environment::{commit, EnvironmentDomain, EnvironmentRead, EnvironmentStage, Intent};
use mw_runtime::actors_save::{ACTORS_DOMAIN, ACTOR_CLOCK_DOMAIN, ACTOR_NAMES_DOMAIN};
use mw_runtime::Domain;
use mw_runtime::{MemoryStore, Registry, ACTOR_KIND};
use mw_world::environment::WEATHER_RAIN;

const A: ChunkPos = ChunkPos::new(0, 0, 0);
const SEED: i64 = 42;

fn open(store: &mut MemoryStore) -> Wildlife {
    let positions = BTreeSet::from([A]);
    Wildlife::open(store, SEED, 0, &positions, Default::default()).unwrap()
}

fn spawn(host: &mut Wildlife, n: i32) {
    for i in 0..n {
        let op = ActorOp::Spawn {
            kind: WANDERER.into(),
            pos_mm: [8000 + i * 300, 8000, 8000],
        };
        host.run_actor_op(op);
    }
}

fn actor_bytes(host: &Wildlife) -> Vec<(&'static str, Vec<u8>)> {
    encode_group(&host.actors).into()
}

fn legacy_registry() -> Registry {
    let mut builder = mw_runtime::RegistryBuilder::default();
    builder.kind(ACTOR_KIND);
    let kinds = [
        WANDERER,
        mw_transport::BOAT_KIND,
        mw_transport::CART_KIND,
        mw_crew::DRONE_KIND,
        mw_crew::TRUCK_KIND,
        mw_transport::MOUNT_KIND,
        mw_village::VILLAGER_KIND,
    ]
    .map(Into::into);
    builder.ids(ACTOR_KIND, kinds).unwrap();
    builder.freeze().unwrap()
}

/// 旧实现的环境推进：直接在 `Environment` 上推进，冻结时还原相位。
fn legacy_env(ticks: &[u64], frozen: bool) -> Vec<u8> {
    let weather = WeatherRegistry::new();
    let mut env = Environment::new(DEFAULT_DAY_MS).unwrap();
    env.set_time_of_day(TimeOfDay::Day.phase_ms(DEFAULT_DAY_MS));
    for &dt in ticks {
        let now = env.sim_ms() + dt;
        let phase = env.phase_ms();
        env.advance_to(now, SEED as u64, &weather);
        if frozen {
            env.set_time_of_day(phase);
        }
    }
    env.to_bytes()
}

#[test]
fn saved_bytes_equal_the_legacy_writers() {
    let mut host = open(&mut MemoryStore::default());
    spawn(&mut host, 3);
    for _ in 0..40 {
        host.tick(50).unwrap();
    }
    let mut store = MemoryStore::default();
    host.save(&mut store).unwrap();
    // 旧实现的生物存档与环境存档。
    let mut legacy = MemoryStore::default();
    let registry = legacy_registry();
    mw_runtime::actors_save::save_to_store(
        &mut legacy,
        &registry,
        host.actors.book(),
        host.actors.clock_ms(),
    )
    .unwrap();
    for name in [ACTORS_DOMAIN, ACTOR_NAMES_DOMAIN, ACTOR_CLOCK_DOMAIN] {
        assert_eq!(
            store.read_state(name).unwrap(),
            legacy.read_state(name).unwrap(),
            "{name}"
        );
    }
    assert_eq!(
        store.read_state(ENVIRONMENT_DOMAIN).unwrap().unwrap(),
        legacy_env(&[50; 40], false)
    );
    // 旧读法读回的台账与时钟和域内一致。
    let (book, clock) = mw_runtime::actors_save::load_from_store(&mut store, &registry).unwrap();
    assert_eq!(clock, 2000);
    assert_eq!(book.active().count(), 3);
    let reopened = open(&mut store);
    assert_eq!(actor_bytes(&reopened), actor_bytes(&host));
}

#[test]
fn ticks_match_the_raw_engines_for_any_step_size() {
    let mut fine = open(&mut MemoryStore::default());
    let mut coarse = open(&mut MemoryStore::default());
    spawn(&mut fine, 3);
    spawn(&mut coarse, 3);
    for _ in 0..40 {
        fine.tick(25).unwrap();
    }
    for _ in 0..5 {
        coarse.tick(200).unwrap();
    }
    assert_eq!(actor_bytes(&fine), actor_bytes(&coarse));
    assert_eq!(fine.env.env().to_bytes(), coarse.env.env().to_bytes());
    assert_eq!(fine.env.env().to_bytes(), legacy_env(&[1000], false));
    assert_eq!(fine.actors.clock_ms(), 1000);
    // 旧实现：直接在台账上整数推进。
    // 种类号按名称次序：载具、工程单位、坐骑和村民都在游走者之前。
    let kind = mw_runtime::Handle(6);
    let specs = std::collections::BTreeMap::from([(kind, WANDERER_SPEC)]);
    let mut book = mw_runtime::ActorBook::new();
    for i in 0..3 {
        let pose = mw_runtime::ActorPose {
            pos_mm: [8000 + i * 300, 8000, 8000],
            vel_mm_s: [0; 3],
            yaw_mdeg: 0,
        };
        book.spawn(kind, WANDERER_SPEC, pose, 0);
    }
    for t in 0..40 {
        book.step_passive(t * 25, 25, SEED as u64, &specs);
    }
    let mut w = mw_runtime::Writer::new();
    book.encode(&mut w);
    assert_eq!(actor_bytes(&fine)[0].1, w.finish());
}

#[test]
fn time_and_weather_commands_go_through_the_environment_domain() {
    let mut host = open(&mut MemoryStore::default());
    assert_eq!(host.sync.revision, 1);
    host.tick(50).unwrap();
    assert_eq!((host.env.rev(), host.sync.revision), (1, 2));
    let (rev, text) = host.adjust_time(ServerTimeOp::Set(6.0)).unwrap();
    assert_eq!((rev, text.as_str()), (3, "time now 6.00h"));
    assert_eq!(
        host.env.env().view(host.env.weather()).phase_ms,
        6 * DEFAULT_DAY_MS / 24
    );
    assert_eq!(host.adjust_time(ServerTimeOp::Query).unwrap().0, 3);
    assert_eq!(host.adjust_time(ServerTimeOp::Freeze(true)).unwrap().0, 4);
    assert!(host.env.frozen());
    let phase = host.env.env().phase_ms();
    for _ in 0..4 {
        host.tick(50).unwrap();
    }
    assert_eq!(host.env.env().phase_ms(), phase);
    assert_eq!(host.env.env().sim_ms(), 250);
    assert_eq!(host.adjust_weather("rain").unwrap(), 9);
    assert_eq!(host.env.env().weather(), WEATHER_RAIN);
    assert!(host.adjust_weather("base:no_such_weather").is_err());
    assert_eq!(host.sync.revision, 9);
    assert_eq!(host.sync.env, *host.env.env());
}

#[test]
fn sleep_wiring_refreshes_the_wire_frame() {
    let mut host = open(&mut MemoryStore::default());
    host.adjust_time(ServerTimeOp::Set(23.0)).unwrap();
    let before = host.sync.clone();
    let state = host.environment_state_mut();
    let intent = Intent {
        op: mw_mod_environment::Op::SkipNight,
        expect_rev: None,
    };
    let checked = EnvironmentDomain::check(&*state, &intent).unwrap();
    let mut stage = EnvironmentStage::default();
    EnvironmentDomain::apply(&*state, &mut stage, &checked.plan).unwrap();
    commit(state, &stage);
    assert_eq!(host.sync, before, "镜像在刷新前不变");
    host.refresh_environment();
    assert_eq!(host.sync.revision, before.revision + 1);
    assert_ne!(host.sync.env.phase_ms(), before.env.phase_ms());
    assert_eq!(host.sync.env.sim_ms(), before.env.sim_ms());
}

#[test]
fn actors_leaving_loaded_chunks_are_parked_and_woken_again() {
    let mut host = open(&mut MemoryStore::default());
    spawn(&mut host, 1);
    host.unload(A);
    assert_eq!(host.actors.book().active().count(), 0);
    host.load(A);
    assert_eq!(host.actors.book().active().count(), 1);
    let before = host.actors.clock_ms();
    host.tick(50).unwrap();
    assert_eq!(host.actors.clock_ms(), before + 50);
    assert!(run_actors(&mut host.actors, ActorOp::Despawn { id: 77 }).is_err());
}
