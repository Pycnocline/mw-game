//! 敌怪命中进体征：命中扣血、致死时遗物同批办完、创造与离线的命中被丢弃、与步长无关。
//! 期望值按体征规则手推：满生命 20 点；受伤后 4000 ms 内不自然回复；每个整游戏秒推进一格。
//! 命中由测试按战斗宿主的做法在每刻推进之后以当前世界毫秒注入。

use super::combat::{CombatServer, MobHit};
use super::life_tick_tests::{health, host, run, P};
use super::state::AuthorityState;
use mw_mod_diet::Intensity;
use mw_mod_player::Mode;

fn armed(health: u32) -> AuthorityState {
    let mut st = host(Intensity::Standard, health);
    st.combat = Some(CombatServer::bare());
    run(&mut st, 1000, 1000); // 立基线：之后的推进量只看游戏时间。
    st
}

fn hit(st: &mut AuthorityState, at_ms: u64, damage: u32) {
    let hit = MobHit {
        at_ms,
        mob: 9,
        player: P,
        damage,
    };
    st.combat.as_mut().unwrap().push_hit(hit);
}

/// 与宿主每刻同序：先推进体征，再在这一刻的末尾注入 `at_ms` 恰为此刻的命中。
fn play(st: &mut AuthorityState, step: u64, until: u64, hits: &[(u64, u32)]) {
    while st.world.now_ms() < until {
        st.world.advance(step).unwrap();
        st.tick_life().unwrap();
        let now = st.world.now_ms();
        for &(at, dmg) in hits.iter().filter(|h| h.0 == now) {
            hit(st, at, dmg);
        }
    }
}

#[test]
fn a_hit_costs_health_and_pauses_regeneration() {
    let mut st = armed(20);
    let rev = st.vitals.stable_rev(P.0);
    hit(&mut st, 1100, 3);
    run(&mut st, 1000, 1000);
    assert_eq!(health(&st), 17, "20 - 3，刚受伤不回复");
    assert_eq!(st.vitals.stable_rev(P.0), rev + 2, "一次受伤加一格推进");
}

#[test]
fn a_long_tick_applies_each_hit_before_the_quantum_it_falls_in() {
    let mut st = armed(20);
    // 乱序放入。一刻跨过第 2、3、4 格：1200 在第 2 格结束前，2500 在第 3 格结束前。
    hit(&mut st, 2500, 4);
    hit(&mut st, 1200, 3);
    run(&mut st, 3000, 3000);
    assert_eq!(health(&st), 13, "20 - 3 - 4；最后一击后只过了两格，不回复");
    let rec = st.vitals.rec(P.0).unwrap();
    assert_eq!(
        rec.snap.since_hurt_ms, 2000,
        "第二击落在第 3 格之前，其后两格各一秒"
    );
}

#[test]
fn a_second_hit_inside_the_same_quantum_is_absorbed_by_invulnerability() {
    let mut st = armed(20);
    hit(&mut st, 1800, 5);
    hit(&mut st, 1200, 3);
    run(&mut st, 1000, 1000);
    // 先到的 1200 扣三点并给 500 ms 无敌；同一格内没有时间流逝，1800 的五点被吸收。
    assert_eq!(health(&st), 17);
}

#[test]
fn the_same_hits_give_the_same_vitals_at_any_step_size() {
    let hits = [(2000, 6), (4000, 5)];
    let mut seen = Vec::new();
    for step in [50, 250, 1000] {
        let mut st = armed(20);
        play(&mut st, step, 7000, &hits);
        // 20 - 6 - 5；末次受伤后只过去 3000 ms，仍不回复。
        assert_eq!(health(&st), 9, "{step}");
        seen.push((*st.vitals.rec(P.0).unwrap(), st.vitals.stable_rev(P.0)));
    }
    assert!(seen.windows(2).all(|w| w[0] == w[1]), "{seen:?}");
}

#[test]
fn a_lethal_hit_finishes_the_relic_in_the_same_commit_and_later_hits_drop() {
    let mut st = armed(10);
    // 身上有东西，死亡处又是空地：遗物箱放在原地附近，物品搬进箱子。
    let mut core = st.players.state.core(P.0).unwrap().clone();
    let reg = st.players.registry();
    let stone = reg.id("berry").expect("sandbox item");
    assert!(core
        .active_mut()
        .give(reg, mw_items::ItemStack::new(stone, 5))
        .is_none());
    st.players.state.insert(P.0, core, 0);
    let grant = super::grants::hash_ticket(&[3; 32]);
    st.grants
        .grant(grant, P, 1, mw_world::ChunkPos::new(0, 0, 0))
        .unwrap();
    hit(&mut st, 1500, 10);
    hit(&mut st, 1600, 4);
    run(&mut st, 1000, 1000);
    let rec = st.vitals.rec(P.0).unwrap();
    assert!(rec.is_dead());
    assert_eq!((rec.death_seq, rec.relic_done), (1, true));
    let notice = st.vitals.notice(P.0).unwrap();
    assert_eq!((notice.seq, notice.moved), (1, 5), "五件物品搬走");
    let at = notice.relic.expect("遗物箱已放");
    assert!(st.chests.lookup(at).0.is_some(), "箱子登记在死亡处");
    let rev = st.vitals.stable_rev(P.0);
    hit(&mut st, 2100, 4);
    run(&mut st, 1000, 3000);
    assert_eq!(
        st.vitals.stable_rev(P.0),
        rev,
        "死者的命中丢弃，死后时间不流逝"
    );
    assert_eq!(st.vitals.rec(P.0).unwrap().death_seq, 1);
}

#[test]
fn creative_and_offline_players_ignore_hits() {
    let mut st = armed(20);
    let mut core = st.players.state.core(P.0).unwrap().clone();
    core.mode = Mode::Creative;
    st.players.state.insert(P.0, core, 0);
    hit(&mut st, 1100, 7);
    let before = st.vitals.stable_rev(P.0);
    run(&mut st, 1000, 1000);
    assert_eq!(health(&st), 20, "创造模式免伤");
    assert_eq!(
        st.vitals.stable_rev(P.0),
        before + 1,
        "只有一格推进，没有受伤的提交"
    );

    let mut st = armed(20);
    st.active_players.clear();
    hit(&mut st, 1100, 7);
    run(&mut st, 1000, 1000);
    assert_eq!(health(&st), 20, "离线玩家的命中丢弃");
    st.active_players
        .insert(P, st.started.elapsed().as_millis() as u64);
    run(&mut st, 1000, 2000);
    assert_eq!(health(&st), 20, "命中不会留到玩家再次上线");
}
