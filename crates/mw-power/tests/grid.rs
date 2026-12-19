//! Acceptance cases from docs/design/power, written as integer arithmetic.

mod common;
mod flow;
mod trunk;

use common::*;
use mw_power::*;

#[test]
fn cable_capacity_pauses_second_load_until_second_cable() {
    let mut spec = GridSpec {
        nodes: 2,
        ..Default::default()
    };
    spec.sources.push(free(0, 1, 4, 0, 1, 100));
    spec.links.push(cable(0, 1, 1, 60));
    let loads = [load(0, 1, 1, 2, 40), load(1, 1, 1, 2, 40)];
    let mut grid = Grid::new(spec.clone());
    grid.set_free_output(0, 100);
    let a = agreed(&grid, &loads);
    assert_eq!(granted(&a), [40, 0]);
    assert_eq!(a.loads[1].wait, Wait::Link(0));
    assert_eq!(a.link_used[0], 40); // the failed second batch returned its 20
    spec.links[0].capacity = 120;
    let mut grid = Grid::new(spec);
    grid.set_free_output(0, 100);
    let a = agreed(&grid, &loads);
    assert_eq!((granted(&a), a.link_used[0]), (vec![40, 40], 80));
}

#[test]
fn overvoltage_isolates_and_transformer_fixes_it() {
    let mut spec = GridSpec {
        nodes: 2,
        ..Default::default()
    };
    spec.sources.push(free(0, 2, 1, 0, 1, 90));
    spec.links.push(cable(0, 1, 2, 90));
    let loads = [load(0, 1, 1, 2, 40)];
    let mut grid = Grid::new(spec.clone());
    grid.set_free_output(0, 90);
    let a = agreed(&grid, &loads);
    assert_eq!(a.loads[0].wait, Wait::Status(TermStatus::Overvoltage));
    spec.links[0] = Link {
        a: 0,
        b: 1,
        kind: LinkKind::Transformer { high_tier: 2 },
        capacity: 90,
    };
    let mut grid = Grid::new(spec);
    grid.set_free_output(0, 90);
    let a = agreed(&grid, &loads);
    assert_eq!((granted(&a), a.link_used[0]), (vec![40], 40));
}

#[test]
fn transformer_capacity_limits_fourth_machine() {
    let mut spec = GridSpec {
        nodes: 2,
        ..Default::default()
    };
    spec.sources.push(free(0, 3, 2, 0, 1, 400));
    spec.links.push(Link {
        a: 0,
        b: 1,
        kind: LinkKind::Transformer { high_tier: 3 },
        capacity: 270,
    });
    let loads: Vec<_> = (0..4).map(|i| load(i, 1, 2, 1, 80)).collect();
    let mut grid = Grid::new(spec);
    grid.set_free_output(0, 400);
    let a = agreed(&grid, &loads);
    assert_eq!(granted(&a), [80, 80, 80, 0]);
    assert_eq!(a.loads[3].wait, Wait::Link(0));
    // Machine 0 finishes; machine 3 now fits at once.
    let a = agreed(&grid, &loads[1..]);
    assert_eq!(granted(&a), [80, 80, 80]);
}

#[test]
fn two_sources_fill_in_index_order() {
    let mut spec = GridSpec {
        nodes: 4,
        ..Default::default()
    };
    spec.sources.push(free(0, 1, 2, 0, 1, 50));
    spec.sources.push(free(1, 1, 2, 1, 1, 50));
    spec.links = vec![cable(0, 2, 1, 60), cable(1, 2, 1, 60), cable(2, 3, 1, 120)];
    let mut grid = Grid::new(spec);
    grid.set_free_output(0, 50);
    grid.set_free_output(1, 50);
    let a = agreed(&grid, &[load(0, 3, 1, 4, 80)]);
    assert_eq!(
        (granted(&a), a.source_out.clone()),
        (vec![80], vec![50, 30])
    );
}

#[test]
fn later_source_of_other_tier_is_isolated() {
    let mut spec = GridSpec {
        nodes: 1,
        ..Default::default()
    };
    spec.sources.push(free(0, 1, 1, 0, 1, 30));
    spec.sources.push(free(0, 2, 1, 1, 1, 90));
    let grid = Grid::new(spec);
    let t = grid.topology();
    assert_eq!(t.source_status, [TermStatus::Ok, TermStatus::TierConflict]);
    assert_eq!(t.segment_tier[0], Some(1));
}

fn generator_grid(mode: ChargeMode) -> Grid {
    let mut spec = GridSpec {
        nodes: 1,
        ..Default::default()
    };
    spec.sources.push(Source {
        port: port(0, 1, 1, 0),
        kind: SourceKind::Fuel,
        priority: 1,
        max_output: 30,
    });
    spec.stores.push(store(0, 1, 1, 50_000, 0, mode));
    let mut grid = Grid::new(spec);
    grid.add_fuel(0, 100 * 30 * 1000);
    grid
}

#[test]
fn charge_any_stores_surplus_then_bridges_the_gap() {
    let mut grid = generator_grid(ChargeMode::Any);
    let loads = [load(0, 0, 1, 1, 25)];
    let a = run(&mut grid, &loads, 0, 100_000);
    assert_eq!((grid.fuel(0), grid.stored(0)), (0, 500_000));
    assert_eq!(granted(&a), [25]); // store takes over
    let a = run(&mut grid, &loads, 100_000, 120_000);
    assert_eq!((grid.stored(0), granted(&a)), (0, vec![0]));
}

#[test]
fn free_only_never_burns_fuel_for_charging() {
    let mut grid = generator_grid(ChargeMode::FreeOnly);
    let loads = [load(0, 0, 1, 1, 25)];
    let a = run(&mut grid, &loads, 0, 120_000);
    assert_eq!((grid.fuel(0), grid.stored(0)), (0, 0));
    assert_eq!(granted(&a), [0]);
}

#[test]
fn free_power_then_store_then_fuel() {
    let mut spec = GridSpec {
        nodes: 1,
        ..Default::default()
    };
    spec.sources.push(free(0, 1, 1, 0, 1, 20));
    spec.sources.push(Source {
        port: port(0, 1, 1, 1),
        kind: SourceKind::Fuel,
        priority: 3,
        max_output: 30,
    });
    spec.stores
        .push(store(0, 1, 1, 50_000, 0, ChargeMode::FreeOnly));
    let mut grid = Grid::new(spec);
    grid.set_free_output(0, 20);
    grid.add_fuel(1, 1_000_000);
    grid.set_stored(0, 10_000_000);
    let loads = [load(0, 0, 1, 2, 50)];
    let a = agreed(&grid, &loads);
    assert_eq!(
        (a.source_out.clone(), a.store_out.clone()),
        (vec![20, 0], vec![30])
    );
    grid.set_stored(0, 0);
    let a = agreed(&grid, &loads);
    assert_eq!(
        (a.source_out.clone(), a.store_out.clone()),
        (vec![20, 30], vec![0])
    );
}

#[test]
fn store_port_limits_discharge() {
    let mut spec = GridSpec {
        nodes: 1,
        ..Default::default()
    };
    spec.stores
        .push(store(0, 1, 1, 50_000, 0, ChargeMode::FreeOnly));
    let mut grid = Grid::new(spec);
    grid.set_stored(0, 50_000_000);
    let a = agreed(&grid, &[load(0, 0, 1, 2, 40)]);
    assert_eq!((granted(&a), a.loads[0].wait), (vec![0], Wait::SourceShort));
}

#[test]
fn leak_only_while_energy_is_held() {
    let mut spec = GridSpec {
        nodes: 1,
        ..Default::default()
    };
    spec.stores
        .push(store(0, 3, 2, 8_000_000, 4, ChargeMode::FreeOnly));
    let mut grid = Grid::new(spec);
    grid.set_stored(0, 8_000_000_000);
    run(&mut grid, &[], 0, 3_600_000);
    assert_eq!(grid.stored(0), 7_985_600_000);
    run(&mut grid, &[], 3_600_000, 2_000_000_000);
    assert_eq!(grid.stored(0), 0);
    run(&mut grid, &[], 2_000_000_000, 2_000_001_000);
    assert_eq!(grid.stored(0), 0);
}

#[test]
fn net_flow_empties_array_exactly_and_load_then_waits() {
    let mut spec = GridSpec {
        nodes: 1,
        ..Default::default()
    };
    spec.sources.push(free(0, 3, 1, 0, 1, 60));
    spec.stores
        .push(store(0, 3, 1, 8_000_000, 4, ChargeMode::FreeOnly));
    let mut grid = Grid::new(spec);
    grid.set_free_output(0, 60);
    grid.set_stored(0, 8_000_000_000);
    let loads = [load(0, 0, 3, 1, 96)];
    let a = run(&mut grid, &loads, 0, 199_999_999);
    assert_eq!(granted(&a), [96]);
    let a = run(&mut grid, &loads, 199_999_999, 200_000_000);
    assert_eq!(grid.stored(0), 0);
    assert_eq!(granted(&a), [0]);
}

#[test]
fn loads_on_one_port_share_its_capacity() {
    let mut spec = GridSpec {
        nodes: 1,
        ..Default::default()
    };
    spec.sources.push(free(0, 1, 4, 0, 1, 100));
    let mut grid = Grid::new(spec);
    grid.set_free_output(0, 100);
    let mut a = load(0, 0, 1, 1, 20);
    a.port.seq = 5;
    let mut b = load(1, 0, 1, 1, 20);
    b.port.seq = 5;
    let r = agreed(&grid, &[a, b]);
    assert_eq!(
        (granted(&r), r.loads[1].wait),
        (vec![20, 0], Wait::PortLimit)
    );
}

#[test]
fn rebuilt_network_keeps_state_and_tolerates_dangling_terminals() {
    let mut spec = GridSpec {
        nodes: 2,
        ..Default::default()
    };
    spec.sources.push(Source {
        port: port(1, 1, 1, 0),
        kind: SourceKind::Fuel,
        priority: 1,
        max_output: 30,
    });
    let mut grid = Grid::new(spec);
    grid.add_fuel(0, 5_000);
    grid.set_network(1, vec![]);
    let a = agreed(&grid, &[load(0, 0, 1, 1, 10)]);
    assert_eq!(granted(&a), [0]);
    grid.set_source_node(0, 0);
    let a = agreed(&grid, &[load(0, 0, 1, 1, 10)]);
    assert_eq!((granted(&a), grid.fuel(0)), (vec![10], 5_000));
}

#[test]
fn insufficient_last_source_reports_nearest_minimum_and_rechecks_after_grant() {
    let mut grid = Grid::new(GridSpec {
        nodes: 4,
        links: vec![cable(0, 1, 1, 10), cable(1, 2, 1, 6), cable(2, 3, 1, 6)],
        sources: vec![free(0, 1, 1, 1, 0, 10)],
        stores: vec![],
    });
    grid.set_free_output(0, 10);
    // A real grant breaks the six-unit tie, leaving only two on edge 1.
    let loads = [
        load(0, 1, 1, 1, 11),
        load(1, 3, 1, 1, 11),
        load(2, 2, 1, 1, 4),
        load(3, 3, 1, 1, 11),
    ];
    let a = agreed(&grid, &loads);
    assert_eq!(a.loads[0].wait, Wait::SourceShort);
    assert_eq!(a.loads[1].wait, Wait::Link(2));
    assert_eq!(a.loads[2].granted, 4);
    assert_eq!(a.loads[3].wait, Wait::Link(1));
    assert_eq!(a.link_used, [4, 4, 0]);
}
