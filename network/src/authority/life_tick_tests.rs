//! 体征与饮食按游戏时间推进：与每刻步长无关、不补未在线的时间、死亡（熔岩）同批办完，
//! 以及周围情况的判定。期望值按体征与饮食规则手推：
//! 自然回复每 1500 ms 一点（受伤已过 4000 ms 的新记录立即可回），标准强度每 240000 ms 掉一格饱腹，
//! 熔岩每 500 ms 一击 4 点，满生命 20 点。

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
        run(&mut st, step, 6000);
        assert_eq!(st.diets.clock[&P.0] - start, 6, "{step}: 六个整秒");
        // 10 + 6000/1500 = 14；饱腹 6000 ms 内不掉。
        assert_eq!(health(&st), 14, "{step}");
        assert_eq!(st.diets.get(P.0).unwrap().bar(), 20);
        run(&mut st, step, 234_000);
        // 饱食不再按时间被动衰减，仍保持 20；生命早已封顶 20。
        assert_eq!((health(&st), st.diets.get(P.0).unwrap().bar()), (20, 20));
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
    run(&mut st, 1000, 3000);
    assert_eq!(
        (health(&st), st.diets.stable_rev(P.0)),
        (12, 3),
        "之后三秒回两点"
    );
    st.hurt(P, 12, DamageSource::Command).unwrap();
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
        let plan = st.plan_tick(P, 1000, env).unwrap();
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
