//! Differential checks against the unrestricted flow allocator.

use mw_power::*;

fn port(node: usize, seq: u32) -> Port {
    Port {
        node,
        seq,
        tier: 4,
        width: 4,
    }
}

fn source(node: usize) -> Source {
    Source {
        port: port(node, 0),
        kind: SourceKind::Fuel,
        priority: 1,
        max_output: 2001,
    }
}

fn cable(a: usize, b: usize) -> Link {
    Link {
        a,
        b,
        kind: LinkKind::Cable { rated_tier: 4 },
        capacity: 2001,
    }
}

fn requests(nodes: &[usize]) -> Vec<LoadReq> {
    nodes
        .iter()
        .enumerate()
        .map(|(id, &node)| LoadReq {
            id,
            port: port(node, id as u32 + 1),
            min_tier: 0,
            demand: 20,
        })
        .collect()
}

fn powered(spec: GridSpec) -> Grid {
    let mut grid = Grid::new(spec);
    for i in 0..grid.spec().sources.len() {
        match grid.spec().sources[i].kind {
            SourceKind::Fuel => grid.add_fuel(i, 2001),
            SourceKind::Free => grid.set_free_output(i, 2001),
        }
    }
    grid
}

fn compare(grid: &Grid, loads: &[LoadReq]) -> Allocation {
    let got = grid.allocate_radial(loads).unwrap();
    assert_eq!(got, grid.allocate(&FlowAllocator, loads));
    got
}

#[test]
fn branches_independent_sources_and_a_single_node_match_flow() {
    let mut spec = GridSpec {
        nodes: 10,
        links: vec![
            cable(1, 0),
            cable(3, 1),
            cable(2, 1),
            cable(5, 6),
            cable(6, 4),
            cable(8, 9),
        ],
        sources: vec![source(6), source(3), source(7)],
        ..Default::default()
    };
    spec.sources[0].kind = SourceKind::Free;
    let mut grid = powered(spec);
    compare(&grid, &[]);
    let loads = requests(&[0, 2, 1, 3, 4, 4, 5, 7]);
    let flows = compare(&grid, &loads);
    assert_eq!(flows.link_used, [20, 60, 20, 20, 40, 0]);
    assert_eq!(flows.source_out, [60, 80, 20]);
    grid.set_free_output(0, 59);
    // The other two sources have spare output but no path to the short tree.
    assert!(grid.allocate_radial(&loads).is_none());
    assert_eq!(grid.dispatch(&loads).loads[6].granted, 0);
    assert!(grid.allocate_radial(&requests(&[8])).is_none());
    compare(&Grid::new(GridSpec::default()), &[]);
}

#[test]
fn seeded_small_forests_match_flow_in_both_cable_directions() {
    let mut seed = 935_u64;
    let mut draw = |bound: usize| {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
        (seed >> 32) as usize % bound
    };
    for nodes in 1..=30 {
        for _ in 0..8 {
            let mut spec = GridSpec {
                nodes,
                ..Default::default()
            };
            for node in 0..nodes {
                if node == 0 || draw(5) == 0 {
                    spec.sources.push(source(node));
                } else {
                    let parent = draw(node);
                    let link = if draw(2) == 0 {
                        cable(node, parent)
                    } else {
                        cable(parent, node)
                    };
                    spec.links.push(link);
                }
            }
            spec.links.reverse();
            let targets: Vec<_> = (0..draw(2 * nodes + 1)).map(|_| draw(nodes)).collect();
            compare(&powered(spec), &requests(&targets));
        }
    }
}

fn line() -> GridSpec {
    GridSpec {
        nodes: 3,
        links: vec![cable(0, 1), cable(1, 2)],
        sources: vec![source(0)],
        ..Default::default()
    }
}

#[test]
fn capacity_constraints_reject_partial_allocations() {
    let loads = requests(&[1, 2]);
    let reject = |grid: Grid| {
        assert!(grid.allocate_radial(&loads).is_none());
        assert!(grid.dispatch(&loads).loads.iter().any(|l| l.granted == 0));
    };
    let mut spec = line();
    spec.links[0].capacity = 39;
    reject(powered(spec));
    let mut spec = line();
    spec.sources[0].max_output = 39;
    reject(powered(spec));
    let mut spec = line();
    spec.sources[0].port.tier = 0;
    spec.sources[0].port.width = 3;
    reject(powered(spec));
    let mut grid = Grid::new(line());
    grid.add_fuel(0, 39);
    reject(grid);
    let mut spec = line();
    spec.links[0].capacity = 40;
    compare(&powered(spec), &loads);
}

#[test]
fn unsupported_topology_is_rejected_even_when_idle() {
    let reject = |edit: fn(&mut GridSpec)| {
        let mut spec = line();
        edit(&mut spec);
        let grid = powered(spec);
        assert!(grid.allocate_radial(&[]).is_none());
        assert!(grid.allocate_radial(&requests(&[1])).is_none());
    };
    reject(|s| s.sources.push(source(2)));
    reject(|s| s.sources[0].port.node = usize::MAX);
    reject(|s| s.links.push(cable(0, 2)));
    reject(|s| s.links.push(cable(1, 2)));
    reject(|s| s.links.push(cable(0, 0)));
    reject(|s| {
        s.nodes += 1;
        s.links.push(cable(3, 3));
    });
    reject(|s| s.links[0].kind = LinkKind::Transformer { high_tier: 4 });
    reject(|s| s.links[0].kind = LinkKind::Cable { rated_tier: 3 });
    reject(|s| {
        s.stores.push(Store {
            port: port(2, 4),
            capacity: 60,
            leak: 0,
            charge: ChargeMode::Any,
            priority: 1,
            shared: None,
        })
    });
}

#[test]
fn malformed_requests_and_shared_ports_require_normal_dispatch() {
    let grid = powered(line());
    let reject = |edit: fn(&mut LoadReq)| {
        let mut loads = requests(&[1, 2, 1]);
        edit(&mut loads[2]);
        assert!(grid.allocate_radial(&loads).is_none());
    };
    reject(|r| r.id = 0);
    reject(|r| r.port.node = usize::MAX);
    reject(|r| r.port.seq = 1);
    reject(|r| r.port = port(0, 0));
    reject(|r| r.port.width = 0);
    reject(|r| r.port.tier = 3);
    reject(|r| r.min_tier = 5);
    reject(|r| r.demand = 10);
    let mut loads = requests(&[1]);
    loads[0].demand = 0;
    assert!(grid.allocate_radial(&loads).is_none());
}
