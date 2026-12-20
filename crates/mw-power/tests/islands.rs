//! Independent generators and routed loads share the same priority order.
#[allow(dead_code)]
mod common;
use common::*;
use mw_power::*;

#[test]
fn layout_and_variable_supply_cover_distinct_changes() {
    let mut fuel = free(1, 1, 1, 2, 0, 20);
    fuel.kind = SourceKind::Fuel;
    let mut grid = Grid::new(GridSpec {
        nodes: 3,
        sources: vec![fuel, free(0, 1, 1, 1, 1, 15)],
        stores: vec![store(2, 1, 1, 1, 0, ChargeMode::Any)],
        ..GridSpec::default()
    });
    grid.add_fuel(0, 60);
    grid.set_free_output(1, 11);
    grid.set_stored(0, 5);
    let input = grid.allocation_input(&[]);
    let layout = grid.layout_token();
    let mut copy = grid.clone();
    let same = |g: &Grid| g.matches_supply(&input.source_avail, &input.store_avail);
    assert!(same(&copy));
    assert!(!copy.matches_supply(&[], &input.store_avail));
    assert!(!copy.matches_supply(&input.source_avail, &[]));

    let batch = copy.dispatch(&[load(0, 1, 1, 1, 20)]);
    copy.advance(&batch, 2);
    assert!(same(&copy)); // fuel still covers max_output
    copy.advance(&batch, 1);
    assert!(!same(&copy));
    copy.add_fuel(0, 20);
    copy.set_free_output(1, 10);
    assert!(!same(&copy));
    copy.set_free_output(1, 11);
    copy.set_stored(0, 6);
    assert!(!same(&copy));
    copy.set_stored(0, 5);
    assert!(same(&copy));
    assert!(layout.ptr_eq(&copy.layout_token()));
    copy.set_source_node(0, 0);
    assert!(same(&copy));
    assert!(!layout.ptr_eq(&copy.layout_token()));
    assert!(layout.ptr_eq(&grid.layout_token()));
}

#[test]
fn exhausted_remote_supplies_stop_masking_the_local_bottleneck() {
    let mut grid = Grid::new(GridSpec {
        nodes: 100,
        links: vec![cable(7, 3, 1, 5)],
        sources: vec![
            free(3, 1, 1, 1, 0, 8),
            free(5, 1, 1, 2, 1, 6),
            free(0, 1, 1, 3, 2, 7),
        ],
        ..GridSpec::default()
    });
    for i in 0..3 {
        grid.set_free_output(i, 30);
    }
    let blocked = load(0, 7, 1, 1, 9);
    let result = agreed(
        &grid,
        &[
            blocked,
            load(1, 0, 1, 1, 7),
            blocked,
            load(2, 5, 1, 1, 6),
            blocked,
            load(3, 7, 1, 1, 5),
        ],
    );
    assert_eq!(result.loads[0].wait, Wait::NoPath);
    assert_eq!(result.loads[2].wait, Wait::NoPath);
    assert_eq!(result.loads[4].wait, Wait::Link(0));
    assert_eq!(result.source_out, [5, 6, 7]);
    assert_eq!(result.link_used, [5]);
}

#[test]
fn additional_ports_have_independent_first_seen_capacities() {
    let mut grid = Grid::new(GridSpec {
        nodes: 1,
        sources: vec![free(0, 0, 10, 0, 0, 100)],
        ..GridSpec::default()
    });
    grid.set_free_output(0, 100);
    let a = load(0, 0, 0, 1, 6);
    let b = load(1, 0, 0, 2, 12);
    let mut wider = a;
    wider.port.width = 3;
    let result = agreed(&grid, &[a, b, wider, b]);
    assert_eq!(granted(&result), [6, 12, 0, 0]);
    assert_eq!(result.loads[2].wait, Wait::PortLimit);
    assert_eq!(result.loads[3].wait, Wait::PortLimit);
}

#[test]
fn padding_with_empty_nodes_keeps_priority_paths_and_charging() {
    let mut seed = 1439_u64;
    let mut draw = |bound: usize| {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
        (seed >> 32) as usize % bound
    };
    for _ in 0..256 {
        let mut spec = GridSpec {
            nodes: 12,
            ..GridSpec::default()
        };
        for _ in 0..(4 + draw(10)) {
            spec.links
                .push(cable(draw(9), draw(9), draw(3) as u8, draw(30) as u64));
        }
        for seq in 0..12 {
            spec.sources
                .push(free(draw(12), 1, 1, seq, draw(4) as u8, draw(31) as u64));
        }
        for _ in 0..4 {
            spec.stores
                .push(store(draw(12), 1, 1, 1, 0, ChargeMode::Any));
        }
        let loads: Vec<_> = (0..24)
            .map(|i| {
                let mut req = load(i, draw(12), 1, 1, draw(32) as u64);
                req.port.seq = draw(2) as u32;
                req
            })
            .collect();
        let mut dense = Grid::new(spec.clone());
        spec.nodes = 200;
        let mut sparse = Grid::new(spec);
        for g in [&mut dense, &mut sparse] {
            for i in 0..12 {
                g.set_free_output(i, 30);
            }
            for i in 0..4 {
                g.set_stored(i, i as u64 * 7);
            }
        }
        for strategy in [&FlowAllocator as &dyn Allocator, &GreedyAllocator] {
            assert_eq!(
                dense.allocate(strategy, &loads),
                sparse.allocate(strategy, &loads)
            );
        }
    }
}
