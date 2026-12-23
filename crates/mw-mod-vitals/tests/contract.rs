//! 域契约：伤害、死亡序号、重生、修订、创造模式与时间切分。

mod common;
use common::*;
use mw_mod_vitals::*;
use mw_runtime::{Domain, Reject, ScopeKey};

const WATER: Surroundings = Surroundings {
    in_lava: false,
    in_water: true,
    head_in_water: true,
    head_in_solid: false,
    below_void: false,
    regen: true,
    fast_regen: false,
    starving: false,
    max_air_ms: 0,
};
const LAND: Surroundings = Surroundings {
    in_lava: false,
    in_water: false,
    head_in_water: false,
    head_in_solid: false,
    below_void: false,
    regen: true,
    fast_regen: false,
    starving: false,
    max_air_ms: 0,
};

#[test]
fn damage_to_death_bumps_seq_once_and_respawn_resets() {
    let mut st = state_with(&[1, 2]);
    let c = run(&mut st, &intent(1, dmg(8, DamageSource::Mob(3)))).unwrap();
    assert_eq!(c.plan.outcome.death, None);
    assert_eq!(st.rec(1).unwrap().health(), 12);
    let c = run(&mut st, &intent(1, dmg(99, DamageSource::Command))).unwrap();
    let death = c.plan.outcome.death.unwrap();
    assert_eq!((death.player, death.seq), (1, 1));
    assert_eq!(death.source, DamageSource::Command);
    assert!(st.rec(1).unwrap().is_dead());
    assert_eq!(st.rec(1).unwrap().death_seq, 1);
    // 死后再受伤、再推进都不产生第二次死亡。
    let c = run(&mut st, &intent(1, dmg(5, DamageSource::Command))).unwrap();
    assert_eq!(c.plan.outcome, Outcome::default());
    let c = run(&mut st, &intent(1, tick(5_000, WATER))).unwrap();
    assert_eq!(c.plan.outcome.death, None);
    assert_eq!(st.rec(1).unwrap().death_seq, 1);
    // 别的玩家不受影响。
    assert_eq!(st.rec(2).unwrap().death_seq, 0);
    // 重生：满血、序号保留；未死亡不能重生。
    run(&mut st, &intent(1, Op::Respawn)).unwrap();
    let r = st.rec(1).unwrap();
    assert_eq!((r.health(), r.is_dead(), r.death_seq), (20, false, 1));
    assert!(matches!(
        run(&mut st, &intent(1, Op::Respawn)),
        Err(Reject::Invalid(_))
    ));
    run(&mut st, &intent(1, dmg(99, DamageSource::Command))).unwrap();
    assert_eq!(st.rec(1).unwrap().death_seq, 2);
}

#[test]
fn drowning_kills_in_a_tick_and_reports_death_once() {
    let mut st = state_with(&[1]);
    let c = run(&mut st, &intent(1, tick(60_000, WATER))).unwrap();
    let death = c.plan.outcome.death.unwrap();
    assert_eq!((death.seq, death.source), (1, DamageSource::Drowning));
    assert_eq!(c.plan.outcome.hits.iter().filter(|h| h.died).count(), 1);
    assert_eq!(st.rec(1).unwrap().death_seq, 1);
}

#[test]
fn tick_is_independent_of_how_time_is_split() {
    let ops = |parts: &[u32]| -> Vec<Op> { parts.iter().map(|&d| tick(d, WATER)).collect() };
    let whole = ops(&[40_000]);
    let fine = ops(&[100; 400]);
    let ragged = ops(&[7, 993, 1_234, 4_321, 33_445]);
    let finish = |plan: &[Op]| {
        let mut st = state_with(&[1]);
        for op in plan {
            run(&mut st, &intent(1, *op)).unwrap();
        }
        *st.rec(1).unwrap()
    };
    let (a, b, c) = (finish(&whole), finish(&fine), finish(&ragged));
    assert_eq!(a, b);
    assert_eq!(a, c);
    assert!(a.is_dead(), "40 s 水下应已溺亡");
    // 恢复也一样：先受伤，再在岸上分别推进 9 s。
    let heal = |parts: &[u32]| {
        let mut st = state_with(&[1]);
        run(&mut st, &intent(1, dmg(10, DamageSource::Mob(1)))).unwrap();
        for &d in parts {
            run(&mut st, &intent(1, tick(d, LAND))).unwrap();
        }
        *st.rec(1).unwrap()
    };
    let (a, b) = (heal(&[9_020]), heal(&[20, 3_000, 6_000]));
    assert_eq!(a.snap, b.snap);
    assert_eq!(a.carry_ms, 9_020 % STEP_MS);
    assert!(a.health() > 10);
    assert!(matches!(
        run(
            &mut state_with(&[1]),
            &intent(1, tick(MAX_TICK_MS + 1, LAND))
        ),
        Err(Reject::Invalid(_))
    ));
}

#[test]
fn stale_pin_missing_player_and_empty_ledger() {
    let mut st = state_with(&[1]);
    let c = run(&mut st, &intent(1, dmg(1, DamageSource::Other))).unwrap();
    assert!(c.ledger.0.is_empty());
    let pin = c.writes[0];
    assert_eq!(pin.scope, scope(1));
    assert_eq!(pin.scope.key, ScopeKey::Player(1));
    assert_eq!(pin.rev, 1);
    assert_eq!(c.reads, c.writes);
    assert_eq!(st.rev(1), 2);
    let view: &dyn VitalsRead = &st;
    let mut stale = intent(1, Op::SetCreative(true));
    stale.expect_rev = Some(1);
    assert_eq!(
        VitalsDomain::check(view, &stale).unwrap_err(),
        Reject::Stale {
            scope: scope(1),
            expected: 1,
            actual: 2
        }
    );
    stale.expect_rev = Some(2);
    assert!(VitalsDomain::check(view, &stale).is_ok());
    assert_eq!(
        VitalsDomain::check(view, &intent(9, Op::Respawn)).unwrap_err(),
        Reject::Missing
    );
    assert!(matches!(
        VitalsDomain::check(view, &intent(1, dmg(0, DamageSource::Other))),
        Err(Reject::Invalid(_))
    ));
}

#[test]
fn creative_ignores_damage_except_command() {
    let mut st = state_with(&[1]);
    run(&mut st, &intent(1, Op::SetCreative(true))).unwrap();
    assert!(st.rec(1).unwrap().creative());
    let c = run(&mut st, &intent(1, dmg(50, DamageSource::Explosion))).unwrap();
    assert_eq!(c.plan.outcome, Outcome::default());
    run(&mut st, &intent(1, tick(30_000, WATER))).unwrap();
    assert_eq!(st.rec(1).unwrap().health(), 20);
    let c = run(&mut st, &intent(1, dmg(50, DamageSource::Command))).unwrap();
    assert_eq!(c.plan.outcome.death.unwrap().seq, 1);
    // 重生保留创造标记。
    run(&mut st, &intent(1, Op::Respawn)).unwrap();
    assert!(st.rec(1).unwrap().creative());
}

#[test]
fn staged_ops_see_each_other() {
    let st = state_with(&[1]);
    let view: &dyn VitalsRead = &st;
    let mut stage = VitalsStage::default();
    for op in [
        dmg(15, DamageSource::Mob(1)),
        dmg(99, DamageSource::Command),
    ] {
        let c = VitalsDomain::check(view, &intent(1, op)).unwrap();
        VitalsDomain::apply(view, &mut stage, &c.plan).unwrap();
    }
    let rec = stage.get(1).unwrap();
    assert_eq!((rec.health(), rec.death_seq), (0, 1));
    // 基础状态未被碰。
    assert_eq!(st.rec(1).unwrap().health(), 20);
}
