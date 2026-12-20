//! 遗物已处理标记：只在死亡中置位、新死亡与重生清零、随存档往返。

mod common;
use common::*;
use mw_mod_vitals::*;
use mw_runtime::System;

fn dead() -> VitalsState {
    let mut st = state_with(&[1]);
    run(&mut st, &intent(1, dmg(999, DamageSource::Command))).unwrap();
    st
}

#[test]
fn mark_needs_current_death_and_works_once() {
    let mut alive = state_with(&[1]);
    let mark = |seq| intent(1, Op::MarkRelic { seq });
    assert!(run(&mut alive, &mark(1)).is_err());

    let mut st = dead();
    assert!(!st.rec(1).unwrap().relic_done);
    assert!(run(&mut st, &mark(2)).is_err(), "序号不符");
    run(&mut st, &mark(1)).unwrap();
    assert!(st.rec(1).unwrap().relic_done);
    assert!(run(&mut st, &mark(1)).is_err(), "不能标记两次");
    assert_eq!(st.rec(1).unwrap().death_seq, 1);
}

#[test]
fn respawn_clears_mark_and_roundtrips_through_save() {
    let mut st = dead();
    run(&mut st, &intent(1, Op::MarkRelic { seq: 1 })).unwrap();
    let sys = VitalsSystem::with_state(st.clone());
    let back = sys.restore(1, &sys.save()).unwrap();
    assert!(back.state().rec(1).unwrap().relic_done);

    run(&mut st, &intent(1, Op::Respawn)).unwrap();
    assert!(!st.rec(1).unwrap().relic_done);
    run(&mut st, &intent(1, dmg(999, DamageSource::Command))).unwrap();
    let rec = st.rec(1).unwrap();
    assert_eq!(rec.death_seq, 2);
    assert!(!rec.relic_done, "新的死亡要重新办");
}
