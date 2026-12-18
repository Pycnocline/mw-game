mod oracle;

use super::common::*;
use mw_power::*;

#[test]
fn split_before_falling_back_to_fuel() {
    let mut spec = GridSpec {
        nodes: 3,
        links: vec![cable(0, 2, 1, 10), cable(0, 1, 1, 30), cable(1, 2, 1, 30)],
        sources: vec![free(0, 1, 2, 0, 1, 40), free(2, 1, 2, 1, 2, 40)],
        ..Default::default()
    };
    spec.sources[1].kind = SourceKind::Fuel;
    let mut grid = Grid::new(spec);
    grid.set_free_output(0, 40);
    grid.add_fuel(1, 40_000);
    let loads = [load(0, 2, 1, 2, 40)];
    assert_eq!(grid.allocate(&GreedyAllocator, &loads).source_out, [10, 30]);
    let a = grid.dispatch(&loads);
    assert_eq!(granted(&a), [40]);
    assert_eq!(a.link_used, [10, 30, 30]);
    assert_eq!(a.source_out, [40, 0]);
    grid.advance(&a, 1000);
    assert_eq!(grid.fuel(1), 40_000);
}

fn crossed(capacity: Power) -> Grid {
    let mut grid = Grid::new(GridSpec {
        nodes: 2,
        links: vec![cable(0, 1, 1, capacity)],
        sources: vec![free(0, 1, 1, 0, 1, 4), free(1, 1, 1, 1, 2, 6)],
        ..Default::default()
    });
    grid.set_free_output(0, 4);
    grid.set_free_output(1, 6);
    grid
}

#[test]
fn reversing_an_earlier_path_preserves_the_batch_and_shares_capacity() {
    let grid = crossed(4);
    let loads = [load(2, 1, 1, 1, 4), load(1, 0, 1, 1, 6)];
    assert_eq!(granted(&grid.allocate(&GreedyAllocator, &loads)), [4, 0]);
    // First load initially draws 4 across the cable. Both loads can run
    // if each uses a local supply and the cable carries 2 the other way.
    let a = grid.dispatch(&loads);
    assert_eq!(granted(&a), [4, 6]);
    assert_eq!(a.source_out, [4, 6]);
    assert_eq!(a.link_used, [2]);
    assert_eq!(crossed(Power::MAX).dispatch(&loads), a);
}

#[test]
fn failed_reversal_rolls_back_even_the_signed_flow() {
    let grid = crossed(4);
    let loads = [
        load(0, 1, 1, 1, 4),
        load(1, 0, 1, 1, 7),
        load(2, 0, 1, 1, 4),
    ];
    let failed = grid.dispatch(&loads[..2]);
    assert_eq!(failed.link_used, [4]);
    assert_eq!(failed.source_out, [4, 0]);
    assert_eq!(failed.loads[1].wait, Wait::SourceShort);
    let a = grid.dispatch(&loads);
    assert_eq!(granted(&a), [4, 0, 4]);
    assert_eq!(a.source_out, [4, 4]);
    assert_eq!(a.link_used, [0]);
}

#[test]
fn never_trade_a_higher_priority_batch_for_more_total_power() {
    let mut grid = crossed(4);
    grid.set_free_output(1, 0);
    let loads = [load(2, 1, 1, 1, 3), load(0, 0, 1, 1, 4)];
    assert_eq!(granted(&grid.dispatch(&loads)), [3, 0]);
}

#[test]
fn a_later_attempt_cannot_relabel_fuel_as_surplus_free_charge() {
    let mut spec = crossed(4).spec().clone();
    spec.sources[0].kind = SourceKind::Fuel;
    spec.stores
        .push(store(0, 1, 1, 200, 0, ChargeMode::FreeOnly));
    let mut grid = Grid::new(spec);
    grid.add_fuel(0, 400);
    grid.set_free_output(1, 6);
    let a = grid.dispatch(&[load(0, 1, 1, 1, 4)]);
    assert_eq!(a.source_out, [4, 0]);
    assert_eq!(a.store_in, [0]);
    assert_eq!(a.link_used, [4]);
}

#[test]
fn parallel_charging_reuses_only_spare_capacity() {
    let mut grid = Grid::new(GridSpec {
        nodes: 2,
        links: vec![cable(0, 1, 1, 3), cable(1, 0, 1, 4), cable(1, 0, 0, 10)],
        sources: vec![free(0, 1, 1, 0, 1, 20)],
        stores: vec![store(1, 1, 1, 200, 0, ChargeMode::FreeOnly)],
    });
    grid.set_free_output(0, 20);
    let a = grid.dispatch(&[load(0, 1, 1, 1, 1)]);
    assert_eq!(a.link_used, [3, 4, 0]);
    assert_eq!(a.store_in, [6]);
    assert_eq!(a.source_out, [7]);
}

#[test]
fn augmenting_path_cancels_a_shortcut_within_one_batch() {
    // First shortest path 0-1-3-5 blocks both branches. To send two
    // units, remove 1-3 and use 0-1-4-5 and 0-2-3-5.
    let edges = [(0, 1), (0, 2), (1, 3), (1, 4), (2, 3), (3, 5), (4, 5)];
    let mut grid = Grid::new(GridSpec {
        nodes: 6,
        links: edges.into_iter().map(|(a, b)| cable(a, b, 1, 1)).collect(),
        sources: vec![free(5, 1, 1, 0, 1, 3)],
        ..Default::default()
    });
    grid.set_free_output(0, 3);
    let loads = [load(0, 0, 1, 1, 3), load(1, 0, 1, 1, 2)];
    let a = grid.dispatch(&loads);
    assert_eq!(granted(&a), [0, 2]);
    assert_eq!(a.loads[0].wait, Wait::Link(0));
    assert_eq!(a.source_out, [2]);
    assert_eq!(a.link_used, [1, 1, 0, 1, 1, 1, 1]);
    assert_eq!(granted(&grid.allocate(&GreedyAllocator, &loads)), [0, 0]);
}
