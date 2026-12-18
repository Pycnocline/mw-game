//! Acceptance cases from decision 0004, by integer arithmetic. Energy is milliunits.

mod common;

use common::*;
use mw_machine::*;
use mw_power::*;

#[test]
fn first_batch_versus_whole_order() {
    // (power, slots, mode, first, whole, energy in units)
    let rows = [
        (32, 1, 0, 10, 100, 2000),
        (80, 2, 0, 10, 50, 2000),
        (80, 4, 0, 10, 30, 2000),
        (80, 4, 1, 6, 30, 2400),
        (160, 4, 1, 6, 18, 2400),
        (32, 4, 0, 10, 100, 2000),
    ];
    for (power, slots, mode, first, whole, energy) in rows {
        let (p, done) = run_order(power, slots, mode);
        // Observed on whole seconds: 6 s and 18 s are whole seconds too.
        assert_eq!(
            done,
            [first * 1000, whole * 1000],
            "row {power}/{slots}/{mode}"
        );
        assert_eq!(p.machine(0).energy_used(), energy * UNIT);
    }
}

#[test]
fn power_too_low_for_overclock_never_starts() {
    let (p, done) = run_order(32, 4, 1);
    assert!(done.is_empty());
    assert_eq!(p.machine(0).input.count(ORE), 100_000);
}

#[test]
fn tier_gates_machine_and_supply() {
    let mut p = plant(100); // supply tier 3
    let mut low = machine(1, 1, 0, 1000);
    let mut r = stamp();
    r.min_tier = 2;
    low.input.insert(ORE, 100);
    low.set_order(r, 1, 0).unwrap();
    let i = p.add_machine(low);
    p.advance_to(0).unwrap();
    assert_eq!(p.machine(i).status(), Status::Idle(Block::TierTooLow));
    // A tier-2 machine on a tier-3 supply is overvolted: only that face is isolated.
    let mut m = machine(2, 1, 1, 1000);
    m.input.insert(ORE, 100);
    m.set_order(stamp(), 1, 0).unwrap();
    let j = p.add_machine(m);
    p.advance_to(1).unwrap();
    assert_eq!(
        p.machine(j).status(),
        Status::Paused(Wait::Status(TermStatus::Overvoltage))
    );
    assert_eq!(p.machine(j).input.count(ORE), 100);
}

#[test]
fn chunking_does_not_change_energy_or_progress() {
    let make = || {
        let mut p = plant(100);
        let mut m = machine(3, 1, 0, 1000);
        m.input.insert(ORE, 100);
        m.set_order(stamp(), 1, 0).unwrap();
        p.add_machine(m);
        p
    };
    let (mut a, mut b) = (make(), make());
    a.advance_to(100).unwrap();
    for t in [20, 40, 60, 80, 100] {
        b.advance_to(t).unwrap();
    }
    assert_eq!(*a.machine(0), *b.machine(0));
    assert_eq!(a.machine(0).energy_used(), 2 * UNIT);
}

#[test]
fn power_dip_pauses_later_batch_and_keeps_progress() {
    let mut p = plant(40);
    let mut m = machine(3, 2, 0, 1000);
    m.input.insert(ORE, 200);
    m.set_order(stamp(), 2, 0).unwrap();
    p.add_machine(m);
    p.advance_to(4_000).unwrap();
    p.grid_mut().set_free_output(0, 20);
    p.advance_to(8_000).unwrap();
    let views = p.machine(0).batches();
    assert_eq!((views[0].progress_ms, views[1].progress_ms), (8_000, 4_000));
    p.grid_mut().set_free_output(0, 40);
    p.advance_to(10_000).unwrap();
    assert_eq!(p.machine(0).output.count(PLATE), 100);
    p.advance_to(14_000).unwrap();
    assert_eq!(p.machine(0).output.count(PLATE), 200);
    assert_eq!(p.machine(0).energy_used(), 400 * UNIT);
}

#[test]
fn shared_cable_runs_orders_one_after_another() {
    let mut spec = GridSpec {
        nodes: 2,
        ..Default::default()
    };
    spec.sources.push(source(100));
    let link = Link {
        a: 0,
        b: 1,
        kind: LinkKind::Cable { rated_tier: 3 },
        capacity: 32,
    };
    spec.links.push(link);
    let mut grid = Grid::new(spec);
    grid.set_free_output(0, 100);
    let mut p = Plant::new(grid, Box::new(GreedyAllocator));
    for seq in 0..2 {
        let mut m = Machine::new(
            3,
            1,
            port(1, 1 + seq),
            Inventory::new(1000),
            Inventory::new(1000),
        );
        m.input.insert(ORE, 100);
        m.set_order(stamp(), 1, 0).unwrap();
        p.add_machine(m);
    }
    p.advance_to(10_000).unwrap();
    assert_eq!(p.machine(0).output.count(PLATE), 100);
    assert_eq!(p.machine(1).status(), Status::Running);
    p.advance_to(20_000).unwrap();
    assert_eq!(p.machine(1).output.count(PLATE), 100);
    let total = p.machine(0).energy_used() + p.machine(1).energy_used();
    assert_eq!(total, 400 * UNIT);
}
