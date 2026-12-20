//! 与 `mw-vitals` 规则逐步对照：本域在固定步长上等价于直接调用规则库。

mod common;
use common::*;
use mw_mod_vitals::*;
use mw_vitals::Vitals;

fn reference(v: &mut Vitals, env: &Surroundings, steps: u32) -> Vec<Hit> {
    (0..steps).flat_map(|_| v.tick(env, STEP_MS)).collect()
}

#[test]
fn lava_then_land_matches_the_rules() {
    let lava = Surroundings {
        in_lava: true,
        ..Surroundings::default()
    };
    let mut st = state_with(&[1]);
    let mut v = Vitals::default();
    let c = run(&mut st, &intent(1, tick(3_000, lava))).unwrap();
    assert_eq!(c.plan.outcome.hits, reference(&mut v, &lava, 60));
    assert_eq!(st.rec(1).unwrap().snap, v.snapshot());
    let land = Surroundings {
        regen: true,
        ..Surroundings::default()
    };
    let c = run(&mut st, &intent(1, tick(12_000, land))).unwrap();
    assert_eq!(c.plan.outcome.hits, reference(&mut v, &land, 240));
    assert_eq!(st.rec(1).unwrap().snap, v.snapshot());
}

#[test]
fn damage_heal_and_floor_match_the_rules() {
    let mut st = state_with(&[1]);
    let mut v = Vitals::default();
    for (src, n) in [
        (DamageSource::Fall, 4),
        (DamageSource::Mob(2), 3),
        (DamageSource::Command, 2),
    ] {
        let c = run(&mut st, &intent(1, dmg(n, src))).unwrap();
        assert_eq!(
            c.plan.outcome.hits,
            v.apply_damage(src, n).into_iter().collect::<Vec<_>>()
        );
    }
    run(&mut st, &intent(1, Op::Heal { amount: 100 })).unwrap();
    v.heal(100);
    assert_eq!(st.rec(1).unwrap().snap, v.snapshot());
    assert_eq!(st.rec(1).unwrap().health(), 20);
    // 环境伤害不致死的配置：生命停在 1。
    let cfg = VitalsConfig {
        env_can_kill: false,
        ..VitalsConfig::default()
    };
    let mut st = VitalsState::new(cfg.clone());
    st.insert(1, VitalsRec::fresh(&cfg), 0);
    let c = run(&mut st, &intent(1, dmg(99, DamageSource::Void))).unwrap();
    assert_eq!(c.plan.outcome.death, None);
    assert_eq!(st.rec(1).unwrap().health(), 1);
}

#[test]
fn respawn_matches_the_rules() {
    let mut st = state_with(&[1]);
    let mut v = Vitals::default();
    run(&mut st, &intent(1, dmg(99, DamageSource::Command))).unwrap();
    v.apply_damage(DamageSource::Command, 99);
    run(&mut st, &intent(1, Op::Respawn)).unwrap();
    v.respawn();
    assert_eq!(st.rec(1).unwrap().snap, v.snapshot());
}
