//! Compare every grant, wait reason, signed-flow magnitude and supply draw with
//! the original breadth-first search before advancing the grid one millisecond.

use super::common::*;
use mw_power::*;

// The fixed traces below come from e6b6d36, before the routing optimization.
// Encode numeric fields explicitly so changes in debug formatting have no effect.
fn step(grid: &mut Grid, loads: &[LoadReq], trace: &mut u64) -> Allocation {
    let a = grid.dispatch(loads);
    let mut add = |value: u64| *trace = (*trace ^ value).wrapping_mul(0x0000_0100_0000_01b3);
    add(a.loads.len() as u64);
    for result in &a.loads {
        add(result.id as u64);
        add(result.granted);
        add(match result.wait {
            Wait::None => 0,
            Wait::PortLimit => 1,
            Wait::SourceShort => 2,
            Wait::NoPath => 3,
            Wait::Status(TermStatus::Ok) => 4,
            Wait::Status(TermStatus::NoSupply) => 5,
            Wait::Status(TermStatus::Overvoltage) => 6,
            Wait::Status(TermStatus::TierTooLow) => 7,
            Wait::Status(TermStatus::TierConflict) => 8,
            Wait::Link(i) => 9 + i as u64,
        });
    }
    for values in [&a.source_out, &a.store_out, &a.store_in, &a.link_used] {
        add(values.len() as u64);
        for &value in values {
            add(value);
        }
    }
    add(grid.next_event_ms(&a).unwrap_or(0));
    grid.advance(&a, 1);
    for i in 0..grid.spec().sources.len() {
        add(grid.fuel(i));
    }
    for i in 0..grid.spec().stores.len() {
        add(grid.stored(i));
    }
    a
}

#[test]
fn long_trunk_fuel_and_load_changes_rewiring_and_islands() {
    let mut trace = 0;
    const N: usize = 128;
    let links: Vec<_> = (1..N)
        .rev()
        .map(|i| {
            let (a, b) = if i % 2 == 0 { (i - 1, i) } else { (i, i - 1) };
            cable(a, b, 1, if i % 5 == 0 { 40 } else { Power::MAX })
        })
        .collect();
    let mut grid = Grid::new(GridSpec {
        nodes: N,
        links: links.clone(),
        sources: (0..N)
            .step_by(8)
            .map(|i| Source {
                kind: SourceKind::Fuel,
                ..free(i, 1, 6, i as u32, (i % 3) as u8, 160)
            })
            .collect(),
        stores: vec![],
    });
    for i in 0..grid.spec().sources.len() {
        grid.add_fuel(i, if i == 0 { 327 } else { 10_000 });
    }
    let mut loads: Vec<_> = (0..N).map(|i| load(i, i, 1, 1, 20)).collect();
    for now in 0..18 {
        match now {
            4 => grid.add_fuel(0, 1000),
            5 => loads[63].demand = 0,
            6 => loads[63].demand = 20,
            7 => loads.reverse(),
            8 => {
                let mut split = links.clone();
                split.remove(N / 2 - 1);
                grid.set_network(N, split);
            }
            10 => grid.set_network(N, links.clone()),
            11 => grid.set_source_node(0, N - 1),
            12 => grid.set_source_node(0, 0),
            13 => {
                let mut fork = links.clone();
                fork[0] = cable(1, N - 1, 1, 0);
                grid.set_network(N, fork);
            }
            14 => grid.set_network(N, links.clone()),
            15 => {
                grid.retire_source(1);
            }
            16 => {
                let i = grid.add_source(free(8, 1, 6, 8, 2, 160));
                grid.set_free_output(i, 160);
            }
            _ => {}
        }
        step(&mut grid, &loads, &mut trace);
    }
    assert_eq!(trace, 0xb5a2_3ecb_6d50_b447);
}

#[test]
fn remote_supply_can_override_the_nearest_bottleneck_on_failure() {
    let mut grid = Grid::new(GridSpec {
        nodes: 4,
        links: vec![cable(0, 1, 1, 3), cable(2, 1, 1, 3)],
        sources: vec![
            free(0, 1, 1, 0, 0, 9),
            free(3, 1, 1, 1, 1, 9),
            free(2, 1, 1, 2, 1, 2),
        ],
        stores: vec![],
    });
    grid.set_free_output(0, 9);
    grid.set_free_output(2, 2);
    let loads = [load(0, 2, 1, 1, 6), load(1, 2, 1, 1, 4)];
    for (remote, wait) in [(0, Wait::Link(1)), (9, Wait::NoPath), (0, Wait::Link(1))] {
        grid.set_free_output(1, remote);
        let a = grid.dispatch(&loads);
        assert_eq!(a.loads[0].wait, wait);
        // Rolling back the failed batch leaves all five local units available.
        assert_eq!(granted(&a), [0, 4]);
        assert_eq!(a.source_out, [3, 0, 1]);
        assert_eq!(a.link_used, [3, 3]);
    }
}

#[test]
fn transformer_storage_loss_and_cycles_during_charge_and_discharge() {
    let mut trace = 0;
    let mut links = vec![
        cable(1, 0, 2, 12),
        Link {
            a: 1,
            b: 2,
            kind: LinkKind::Transformer { high_tier: 2 },
            capacity: 9,
        },
        cable(3, 2, 1, 7),
        cable(2, 4, 1, 8),
    ];
    let mut grid = Grid::new(GridSpec {
        nodes: 5,
        links: links.clone(),
        sources: vec![
            Source {
                kind: SourceKind::Fuel,
                ..free(0, 2, 1, 0, 2, 12)
            },
            free(3, 1, 1, 1, 0, 30),
            free(4, 2, 1, 2, 0, 90),
        ],
        stores: vec![
            store(1, 2, 1, 1, 1, ChargeMode::FreeOnly),
            store(4, 1, 1, 1, 3, ChargeMode::Any),
        ],
    });
    grid.add_fuel(0, 37);
    grid.set_free_output(2, 90); // Conflicting tier.
    grid.set_stored(0, 5);
    grid.set_stored(1, 18);
    let mut loads = [
        load(0, 0, 1, 1, 1), // Overvoltage.
        load(1, 4, 2, 1, 1), // Tier too low.
        load(2, 3, 1, 1, 11),
        load(3, 4, 1, 1, 7),
    ];
    for now in 0..20 {
        match now {
            2 => grid.set_free_output(1, 30),
            4 => loads[2].demand = 0,
            5 => links.push(cable(3, 4, 1, 2)), // Cycle.
            7 => links.push(cable(4, 2, 1, 3)), // Parallel cables.
            9 => grid.set_free_output(1, 0),
            10 => links.truncate(4),
            12 => links[2] = cable(3, 2, 0, 7), // Below segment tier.
            13 => grid.set_free_output(1, 30),
            15 => links[2] = cable(3, 2, 1, 7),
            16 => grid.set_store_node(1, 2),
            _ => {}
        }
        if matches!(now, 5 | 7 | 10 | 12 | 15) {
            grid.set_network(5, links.clone());
        }
        let a = step(&mut grid, &loads, &mut trace);
        assert_eq!(a.loads[0].wait, Wait::Status(TermStatus::Overvoltage));
        assert_eq!(a.loads[1].wait, Wait::Status(TermStatus::TierTooLow));
        assert_eq!(a.source_out[2], 0);
    }
    assert_eq!(trace, 0x2d56_4765_658c_db3d);
}

// Append self-loops to force cyclic fallback on every island. BFS always
// skips its current node, so edge order, bottleneck indices and tiers survive.
fn compare_bfs(grid: &Grid, loads: &[LoadReq]) {
    let mut cyclic = grid.clone();
    let mut links = grid.spec().links.clone();
    let nodes = grid.spec().nodes;
    let original = links.len();
    links.extend((0..nodes).map(|n| cable(n, n, MAX_TIER, 0)));
    cyclic.set_network(nodes, links);
    for allocator in [&GreedyAllocator as &dyn Allocator, &FlowAllocator] {
        let mut expected = cyclic.allocate(allocator, loads);
        assert!(expected.link_used[original..].iter().all(|&v| v == 0));
        expected.link_used.truncate(original);
        assert_eq!(grid.allocate(allocator, loads), expected);
    }
}

#[test]
fn seeded_forests_with_shared_ports_and_changing_priorities() {
    let mut trace = 0;
    let mut seed = 1049_u64;
    let mut draw = |bound: usize| {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
        (seed >> 32) as usize % bound
    };
    for nodes in 2..=35 {
        for _ in 0..6 {
            let mut spec = GridSpec {
                nodes,
                ..GridSpec::default()
            };
            for i in 1..nodes {
                if draw(8) == 0 {
                    continue;
                }
                let p = draw(i);
                let (a, b) = if draw(2) == 0 { (i, p) } else { (p, i) };
                spec.links.push(cable(a, b, 1, draw(40) as u64));
            }
            for i in 0..2 + draw(nodes) {
                spec.sources
                    .push(free(draw(nodes), 1, 1, i as u32, draw(3) as u8, 30));
            }
            let mut grid = Grid::new(spec);
            for i in 0..grid.spec().sources.len() {
                grid.set_free_output(i, draw(40) as u64);
            }
            let mut loads: Vec<_> = (0..nodes * 2)
                .map(|i| {
                    let mut req = load(i, draw(nodes), 1, 1, draw(35) as u64);
                    req.port.seq = 100 + draw(3) as u32;
                    req
                })
                .collect();
            compare_bfs(&grid, &loads);
            step(&mut grid, &loads, &mut trace);
            loads.rotate_left(draw(nodes));
            grid.set_free_output(0, 0);
            compare_bfs(&grid, &loads);
            step(&mut grid, &loads, &mut trace);
        }
    }
    assert_eq!(trace, 0xd6c3_3df4_6119_93dd);
}

#[test]
fn one_generator_per_machine_uses_the_first_sources_up_to_the_cable_limit() {
    const N: usize = 120;
    let mut grid = Grid::new(GridSpec {
        nodes: N,
        links: (1..N).map(|i| cable(i - 1, i, 1, 60)).collect(),
        sources: (0..N)
            .map(|i| Source {
                kind: SourceKind::Fuel,
                ..free(i, 1, 1, i as u32, 3, 30)
            })
            .collect(),
        stores: vec![],
    });
    for i in 0..N {
        grid.add_fuel(i, 600);
    }
    let loads: Vec<_> = (0..N).map(|i| load(i, i, 1, 1, 20)).collect();
    let a = grid.dispatch(&loads);
    assert_eq!(granted(&a), vec![20; N]);
    // Six generators each export ten. Once the trunk carries sixty, the
    // middle sources can only replace local demand. The last three are idle.
    assert_eq!(a.source_out[..6], [30; 6]);
    assert_eq!(a.source_out[6..N - 3], [20; N - 9]);
    assert_eq!(a.source_out[N - 3..], [0; 3]);
    assert_eq!(a.link_used[..5], [10, 20, 30, 40, 50]);
    assert_eq!(a.link_used[5..N - 3], [60; N - 8]);
    assert_eq!(a.link_used[N - 3..], [40, 20]);
}
