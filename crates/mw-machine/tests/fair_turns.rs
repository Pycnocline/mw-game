//! 缺电时同档机器轮流整批开工，保电档优先、后台档最先停。

mod common;
use common::*;
use mw_machine::*;

/// `power` 只够一批时的 `n` 台同样的机器。
fn line(power: u64, n: u32) -> Plant {
    let mut p = plant(power);
    p.set_fair_turns(true);
    for seq in 0..n {
        let mut m = machine(3, 1, seq, 1_000_000);
        m.input.insert(ORE, 10_000);
        m.set_order(stamp(), 100, 0).unwrap();
        p.add_machine(m);
    }
    p
}

fn made(p: &Plant, n: usize) -> Vec<u32> {
    (0..n).map(|i| p.machine(i).output.count(PLATE)).collect()
}

#[test]
fn equal_machines_take_turns_one_whole_batch_each() {
    let mut p = line(20, 3);
    p.advance_to(90_000).unwrap();
    assert_eq!(made(&p, 3), [300, 300, 300]);
}

#[test]
fn without_turns_the_first_machine_keeps_the_power() {
    let mut p = plant(20);
    for seq in 0..2 {
        let mut m = machine(3, 1, seq, 1_000_000);
        m.input.insert(ORE, 10_000);
        m.set_order(stamp(), 100, 0).unwrap();
        p.add_machine(m);
    }
    p.advance_to(60_000).unwrap();
    assert_eq!(made(&p, 2), [600, 0]);
}

#[test]
fn protected_runs_first_and_background_is_shed() {
    let mut p = line(40, 3);
    p.machine_mut(0).set_power_class(PowerClass::Background);
    p.machine_mut(2).set_power_class(PowerClass::Protected);
    p.advance_to(60_000).unwrap();
    assert_eq!(made(&p, 3), [0, 600, 600]);
}

#[test]
fn a_newly_protected_machine_pauses_a_background_batch_without_losing_it() {
    let mut p = line(20, 2);
    p.machine_mut(0).set_power_class(PowerClass::Background);
    p.machine_mut(1).set_order(stamp(), 0, 0).unwrap();
    p.advance_to(4_000).unwrap();
    p.machine_mut(1).set_order(stamp(), 1, 0).unwrap();
    p.machine_mut(1).set_power_class(PowerClass::Protected);
    // 在制先于开工：这一批照常做完，下一次开工才让给保电档。
    p.advance_to(30_000).unwrap();
    assert_eq!(made(&p, 2), [200, 100]);
}

#[test]
fn cutting_the_span_differently_changes_nothing() {
    let (mut whole, mut steps) = (line(40, 5), line(40, 5));
    whole.advance_to(123_456).unwrap();
    for t in (1..=123_456).step_by(777) {
        steps.advance_to(t).unwrap();
    }
    steps.advance_to(123_456).unwrap();
    for i in 0..5 {
        assert_eq!(*whole.machine(i), *steps.machine(i), "machine {i}");
    }
}

#[test]
fn a_saved_queue_resumes_in_the_same_order() {
    let (mut kept, mut loaded) = (line(20, 3), line(20, 3));
    kept.advance_to(25_000).unwrap();
    loaded.advance_to(25_000).unwrap();
    for i in 0..3 {
        let state = loaded.machine_state(i);
        assert_eq!(state.turn, kept.machine(i).power_turn());
        loaded.machine_mut(i).restore(state);
    }
    kept.advance_to(90_000).unwrap();
    loaded.advance_to(90_000).unwrap();
    assert_eq!(made(&kept, 3), made(&loaded, 3));
}

#[test]
fn power_on_another_grid_does_not_stop_the_turns() {
    let mut spec = mw_power::GridSpec {
        nodes: 2,
        ..Default::default()
    };
    spec.sources.push(source(20));
    let mut other = source(1_000);
    other.port.node = 1;
    spec.sources.push(other);
    let mut grid = mw_power::Grid::new(spec);
    grid.set_free_output(0, 20);
    grid.set_free_output(1, 1_000);
    let mut p = Plant::new(grid, Box::new(mw_power::FlowAllocator));
    p.set_fair_turns(true);
    for seq in 0..3 {
        let mut m = machine(3, 1, seq, 1_000_000);
        m.input.insert(ORE, 10_000);
        m.set_order(stamp(), 100, 0).unwrap();
        p.add_machine(m);
    }
    p.advance_to(90_000).unwrap();
    assert_eq!(made(&p, 3), [300, 300, 300]);
}

#[test]
fn a_reload_that_restarts_the_clock_keeps_the_waiters_ahead() {
    let mut kept = line(20, 3);
    kept.advance_to(1_005_000).unwrap();
    // 新厂的时钟从零开始，机器状态照搬。
    let mut loaded = line(20, 3);
    for i in 0..3 {
        let state = kept.machine_state(i);
        loaded.machine_mut(i).restore(state);
    }
    let before = made(&kept, 3);
    kept.advance_to(1_305_000).unwrap();
    loaded.advance_to(300_000).unwrap();
    let gained: Vec<_> = made(&kept, 3)
        .iter()
        .zip(&before)
        .map(|(a, b)| a - b)
        .collect();
    let again: Vec<_> = made(&loaded, 3)
        .iter()
        .zip(&before)
        .map(|(a, b)| a - b)
        .collect();
    assert_eq!(gained, again);
}
