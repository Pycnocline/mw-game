//! 体征与饮食按游戏时间推进：与每刻步长无关、不补未在线的时间、死亡（熔岩）同批办完，
//! 期望值按双层饱食与活动消耗规则手推：
//! 受伤已过 4000 ms 的记录立即可回，满饱食+饱和度每 500 ms 快回 1 点，
//! 饱和度耗尽后饱食 >= 18 时每 4000 ms 常规回 1 点，熔岩每 500 ms 一击 4 点，满生命 20 点。

use super::state::AuthorityState;
use super::terrain::TerrainModule;
use mw_mod_diet::{Intensity, PlayerDiet};
use mw_mod_vitals::{DamageSource, VitalsRec};
use mw_runtime::{ModuleSet, WorldConfig};
use mw_session::PlayerId;
use mw_world::{Chunk, ChunkPos, LocalPos, NameTable};
use std::sync::Arc;

pub(super) const P: PlayerId = PlayerId(1);
pub(super) const SPOT: [f64; 3] = [3.5, 1.0, 3.5];

/// 石板地（y=0）、(3,1,3) 与 (3,2,3) 是熔岩、(5,1,3) 与 (5,2,3) 是水的小世界，玩家站在熔岩里。
pub(super) fn host(level: Intensity, health: u32) -> AuthorityState {
    let names = Arc::new(NameTable::from_names(
        ["air", "stone", "lava", "water", "chest"]
            .map(|n| format!("base:{n}"))
            .into(),
    ));
    let mut chunk = Chunk::default();
    for x in 0..16 {
        for z in 0..16 {
            chunk.set(LocalPos::new(x, 0, z), mw_world::BlockId(1));
        }
    }
    for y in [1, 2] {
        chunk.set(LocalPos::new(3, y, 3), mw_world::BlockId(2));
        chunk.set(LocalPos::new(5, y, 3), mw_world::BlockId(3));
    }
    let mut set = ModuleSet::new();
    set.add(TerrainModule::new(
        (*names).clone(),
        [(ChunkPos::new(0, 0, 0), chunk)].into(),
    ));
    let world = set.build(WorldConfig::default()).unwrap();
    let mut st = AuthorityState::for_test(
        world,
        names.clone(),
        names,
        Default::default(),
        Default::default(),
    );
    st.admit_player(P, None, SPOT, 0);
    st.diets.state.insert(P.0, PlayerDiet::new(level));
    let cfg = st.vitals.state.config().clone();
    let mut rec = VitalsRec::fresh(&cfg);
    rec.snap.health = health;
    st.vitals.state.insert(P.0, rec, 0);
    st.active_players.insert(P, 0);
    st
}

/// 推进游戏时间 `total` 毫秒，每次 `step` 毫秒，每次之后调一次宿主的每刻入口。
pub(super) fn run(st: &mut AuthorityState, step: u64, total: u64) {
    for _ in 0..total / step {
        st.world.advance(step).unwrap();
        st.tick_life().unwrap();
    }
}

pub(super) fn health(st: &AuthorityState) -> u32 {
    st.vitals.rec(P.0).unwrap().health()
}

#[test]
fn the_same_game_time_gives_the_same_state_at_any_step_size() {
    let mut seen = Vec::new();
    for step in [50, 250, 1000] {
        let mut st = host(Intensity::Standard, 10);
        run(&mut st, 1000, 1000); // 先让玩家有基线，之后的推进量只看游戏时间。
        let start = st.diets.clock[&P.0];
        run(&mut st, step, 8000);
        assert_eq!(st.diets.clock[&P.0] - start, 8, "{step}: 八个整秒");
        // 前 2 秒满饱食+饱和度快速回血（10 -> 12 -> 14，耗光饱和度），随后常规每 4 秒 1 点（14 -> 15）。
        assert_eq!(health(&st), 15, "{step}");
        assert!(
            st.diets.get(P.0).unwrap().bar() < 20,
            "回血应消耗饱和度与饱食度"
        );
        run(&mut st, step, 232_000);
        // 饱和度耗尽后常规回血至 16 HP（饱食度降至 16，低于 18 停止自然回复），三种步长完全一致。
        assert_eq!((health(&st), st.diets.get(P.0).unwrap().bar()), (16, 16));
        seen.push((st.diets.get(P.0).unwrap().clone(), st.diets.stable_rev(P.0)));
    }
    assert!(
        seen.windows(2).all(|w| w[0] == w[1]),
        "三种步长的饮食与修订完全相同"
    );
    assert_eq!(seen[0].1, 240, "每个整秒提交一次");
}

#[test]
fn time_before_a_player_is_online_is_not_made_up_and_dead_players_stop() {
    let mut st = host(Intensity::Standard, 10);
    st.active_players.clear();
    run(&mut st, 1000, 10_000);
    assert_eq!(
        (health(&st), st.diets.stable_rev(P.0)),
        (10, 0),
        "没人在线不推进"
    );
    st.active_players.insert(P, 0);
    run(&mut st, 1000, 1000); // 入线的这一刻只立基线。
    assert_eq!((health(&st), st.diets.stable_rev(P.0)), (10, 0));
    run(&mut st, 1000, 8000);
    assert_eq!(
        (health(&st), st.diets.stable_rev(P.0)),
        (15, 8),
        "前 2 秒快回至 14，随后常规回血至 15"
    );
    st.hurt(P, 15, DamageSource::Command).unwrap();
    assert!(st.vitals.rec(P.0).unwrap().is_dead());
    let rev = st.diets.stable_rev(P.0);
    run(&mut st, 1000, 5000);
    assert_eq!(st.diets.stable_rev(P.0), rev, "死亡后时间不再流逝");
}

#[test]
fn standing_in_lava_kills_inside_the_tick_and_the_diet_moves_with_it() {
    let mut st = host(Intensity::Standard, 20);
    let env = st.surroundings_at([3.5, 1.0, 3.5]).unwrap();
    assert!(env.in_lava && !env.in_water);
    let mut quanta = 0;
    while !st.vitals.rec(P.0).unwrap().is_dead() {
        let plan = st
            .plan_tick(P, 1000, env, mw_mod_diet::Activity::default())
            .unwrap();
        let done = st.commit_hurt(
            plan,
            (P, mw_session::OpId(0), 0, mw_session::Digest(0)),
            super::handoff::Ledger::Server,
            &[],
        );
        done.unwrap();
        quanta += 1;
        assert!(quanta <= 3, "20 点生命每 500 ms 掉 4 点，3 秒内必死");
    }
    let rec = st.vitals.rec(P.0).unwrap();
    assert_eq!(
        (rec.death_seq, rec.relic_done),
        (1, true),
        "遗物在同一次提交里办完"
    );
    assert_eq!(st.diets.stable_rev(P.0), quanta, "每一步饮食都随体征推进");
    assert_eq!(st.vitals.notice(P.0).map(|n| n.seq), Some(1));
}

#[test]
fn surroundings_follow_the_blocks_around_the_feet() {
    let st = host(Intensity::Relaxed, 20);
    let lava = st.surroundings_at([3.5, 1.0, 3.5]).unwrap();
    assert!(lava.in_lava && !lava.head_in_water && !lava.head_in_solid && !lava.below_void);
    let water = st.surroundings_at([5.5, 1.0, 3.5]).unwrap();
    assert!(water.in_water && water.head_in_water && !water.in_lava);
    let dry = st.surroundings_at([8.5, 1.0, 8.5]).unwrap();
    assert!(!dry.in_water && !dry.in_lava && dry.regen);
    let void = st.surroundings_at([8.5, -40.0, 8.5]).unwrap();
    assert!(void.below_void);
    let buried = st.surroundings_at([8.5, -1.0, 8.5]).unwrap();
    assert!(buried.head_in_solid, "头在石板里");
}

#[test]
fn server_activity_drains_saturation_and_food_and_clears_pending() {
    let mut st = host(Intensity::Standard, 20);
    run(&mut st, 1000, 1000); // 立基线
    let before = st.diets.get(P.0).unwrap().clone();
    assert_eq!((before.bar(), before.saturation()), (20, 5_000));
    // 疾跑 40 m（4.0 消耗）+ 跳跃 20 次（1.0 消耗）= 5.0 消耗，扣减饱和度。
    st.diets.record_activity(
        P.0,
        mw_mod_diet::Activity {
            sprint_mm: 40_000,
            jumps: 20,
            ..Default::default()
        },
    );
    run(&mut st, 1000, 1000);
    let after = st.diets.get(P.0).unwrap();
    assert!(
        after.saturation() < before.saturation(),
        "权威活动消耗应扣减饱和度"
    );
    // 再次推进 1 秒，先前已清空，静止不再额外消耗。
    let sat_after = after.saturation();
    let bar_after = after.bar();
    run(&mut st, 1000, 1000);
    let idle = st.diets.get(P.0).unwrap();
    assert_eq!((idle.bar(), idle.saturation()), (bar_after, sat_after));
}

#[test]
fn low_food_blocks_sprint_flag() {
    let mut st = host(Intensity::Standard, 20);
    assert!(!st.diets.sprint_blocked(P.0));
    st.diets
        .state
        .insert(P.0, PlayerDiet::from_text("standard 6").unwrap());
    assert!(st.diets.sprint_blocked(P.0));
}

#[test]
fn client_and_server_agree_on_fluid_class_for_water_lava_and_solids() {
    use mw_world::BlockRegistry;
    let mut client_reg = mw_world::Registry::new();
    mw_worldgen::Palette::register(&mut client_reg).unwrap();
    let server_reg = super::block_table::reference().unwrap();
    for name in [
        "base:water",
        "base:water_flow1",
        "base:lava",
        "base:lava_flow1",
        "base:stone",
        "base:air",
    ] {
        let c = client_reg
            .lookup(name)
            .and_then(|id| client_reg.fluid_class(id));
        let s = server_reg
            .lookup(name)
            .and_then(|id| server_reg.fluid_class(id));
        assert_eq!(c, s, "客户端与服务端对 {name} 的流体分类应一致");
    }
}

#[test]
fn server_breath_gear_extends_max_air_to_45_seconds() {
    let mut st = host(Intensity::Standard, 20);
    let reg = mw_items::ItemRegistry::from_json(
        r#"{"items":[{"key":"module_gill","name":"水行模块","category":"other"}]}"#,
    )
    .unwrap();
    let gill = reg.id("module_gill").unwrap();
    let recipes = mw_items::RecipeRegistry::from_json(&reg, r#"{"recipes":[]}"#).unwrap();
    let mut core = st.players.state.core(P.0).unwrap().clone();
    st.players =
        super::players::Players::new(std::sync::Arc::new(reg), std::sync::Arc::new(recipes));
    core.active_mut()
        .trinkets
        .set(0, Some(mw_items::ItemStack::new(gill, 1)));
    st.players.state.insert(P.0, core, 0);
    let env = st.surroundings(P);
    assert_eq!(env.max_air_ms, 45_000);
}
