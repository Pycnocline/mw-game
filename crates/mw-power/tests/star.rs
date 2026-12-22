//! Compare paged star allocations with the unchanged flow solver.

use mw_power::*;

struct ReversePages;

impl PageExecutor for ReversePages {
    fn for_each<T: Send, F: Fn(usize, &mut [T]) + Sync + Send>(
        &self,
        data: &mut [T],
        page_size: usize,
        f: F,
    ) {
        for (i, page) in data.chunks_mut(page_size).enumerate().rev() {
            f(i * page_size, page);
        }
    }
}

fn port(node: usize, seq: u32) -> Port {
    Port {
        node,
        seq,
        tier: 7,
        width: 1,
    }
}

fn request(id: usize, node: usize) -> LoadReq {
    LoadReq {
        id,
        port: port(node, id as u32 + 1),
        min_tier: 1,
        demand: 20,
    }
}

fn star(supply: Power, capacities: &[Power]) -> GridSpec {
    // Nonzero source node, mixed cable orientations and reversed link indices.
    let root = capacities.len();
    let source = Source {
        port: port(root, 0),
        kind: SourceKind::Fuel,
        priority: 0,
        max_output: supply,
    };
    let links = capacities
        .iter()
        .enumerate()
        .rev()
        .map(|(i, &capacity)| {
            let (a, b) = if i % 2 == 0 { (root, i) } else { (i, root) };
            Link {
                a,
                b,
                kind: LinkKind::Cable { rated_tier: 7 },
                capacity,
            }
        })
        .collect();
    GridSpec {
        nodes: root + 1,
        links,
        sources: vec![source],
        stores: vec![],
    }
}

fn fueled(spec: GridSpec) -> Grid {
    let mut grid = Grid::new(spec);
    grid.add_fuel(0, 150_000_000_000);
    grid
}

fn compare(grid: &Grid, loads: &[LoadReq], sizes: &[usize]) {
    let oracle = grid.dispatch(loads);
    for &size in sizes {
        assert_eq!(
            grid.allocate_star(loads, &ReversePages, size).as_ref(),
            Some(&oracle),
            "page size {size}, requests {}",
            loads.len()
        );
    }
}

#[test]
fn exhaustive_interleaved_requests_match_flow() {
    let mut cases = 0;
    for a in 1..=3 {
        for b in 1..=3 {
            for supply in 0..=6 {
                let grid = fueled(star(supply * 20, &[a * 20, b * 20]));
                for len in 1..=6 {
                    for mask in 0..1usize << len {
                        let loads: Vec<_> =
                            (0..len).map(|id| request(id, (mask >> id) & 1)).collect();
                        compare(&grid, &loads, &[1, 2, 3, 7]);
                        cases += 1;
                    }
                }
            }
        }
    }
    assert_eq!(cases, 7_938);
}

#[test]
fn dense_hundred_thousand_loads_match_flow() {
    let loads: Vec<_> = (0..100_000).map(|id| request(id, id / 1_000)).collect();
    for supply in [1_500_000, 2_000_000] {
        let mut spec = star(supply, &[81_000; 100]);
        spec.sources[0].port.width = 100;
        compare(&fueled(spec), &loads, &[256, 512, 1_024]);
    }
}

#[test]
fn effective_supply_handles_fuel_free_output_and_port_limit() {
    let loads = [request(0, 0), request(1, 0), request(2, 1)];
    let mut grid = Grid::new(star(60, &[20, 40]));
    compare(&grid, &[], &[1, 512]);
    for fuel in [0, 20, 20] {
        grid.add_fuel(0, fuel);
        compare(&grid, &loads, &[1, 2, usize::MAX]);
    }
    grid.add_fuel(0, 1);
    assert!(grid.allocate_star(&loads, &ReversePages, 2).is_none());

    let mut spec = star(40, &[0, 40]);
    spec.sources[0].kind = SourceKind::Free;
    let mut grid = Grid::new(spec);
    for output in [0, 20, 51] {
        grid.set_free_output(0, output);
        compare(&grid, &loads, &[1, 2, 3]);
    }
    let mut spec = star(u64::MAX, &[40, 40]);
    spec.sources[0].port.tier = 0;
    spec.sources[0].port.width = 2;
    let loads = loads.map(|load| LoadReq {
        min_tier: 0,
        ..load
    });
    compare(&fueled(spec), &loads, &[1, 2, 4]);
}

#[test]
fn port_identity_and_invalid_requests() {
    let grid = fueled(star(100, &[100, 100]));
    let mut loads = [request(0, 0), request(1, 1), request(2, 0)];
    loads[1].port.seq = loads[0].port.seq; // Same sequence on a different leaf.
    compare(&grid, &loads, &[1, 2, 4]);
    assert!(grid.allocate_star(&loads, &ReversePages, 0).is_none());

    let mut invalid = |edit: fn(&mut LoadReq)| {
        loads[2] = request(2, 0);
        edit(&mut loads[2]);
        for page_size in [1, 2, 3] {
            assert!(grid
                .allocate_star(&loads, &ReversePages, page_size)
                .is_none());
        }
    };
    invalid(|r| r.port.seq = 1);
    invalid(|r| r.port.seq = 0);
    invalid(|r| r.port.node = 2);
    invalid(|r| r.port.node = usize::MAX);
    invalid(|r| r.port.width = 0);
    invalid(|r| r.port.tier = 6);
    invalid(|r| r.min_tier = 8);
    invalid(|r| r.id = 1);
    invalid(|r| r.demand = 10);
    loads[0].demand = 0;
    assert!(grid.allocate_star(&loads[..1], &ReversePages, 1).is_none());
}

#[test]
fn unsupported_strategies_and_networks_are_rejected() {
    assert!(FlowAllocator.supports_flow_windows());
    assert!(!GreedyAllocator.supports_flow_windows());
    let loads = [request(0, 0), request(1, 1)];
    let reject = |edit: fn(&mut GridSpec)| {
        let mut spec = star(40, &[20, 40]);
        edit(&mut spec);
        assert!(fueled(spec)
            .allocate_star(&loads, &ReversePages, 1)
            .is_none());
    };
    reject(|s| s.sources.push(s.sources[0]));
    reject(|s| s.sources[0].port.node = usize::MAX);
    reject(|s| s.sources[0].max_output = 39);
    reject(|s| {
        s.stores.push(Store {
            port: port(0, 8),
            capacity: 100,
            leak: 0,
            priority: 0,
            charge: ChargeMode::Any,
            shared: None,
        })
    });
    reject(|s| s.nodes += 1);
    reject(|s| s.links[0].capacity = 39);
    reject(|s| s.links[0].kind = LinkKind::Cable { rated_tier: 6 });
    reject(|s| s.links[1].kind = LinkKind::Transformer { high_tier: 7 });
    reject(|s| s.links[0] = s.links[1]);
    reject(|s| s.links[0].a = 2); // Self-loop.
    reject(|s| s.links[0].b = 0); // Daisy chain.
    reject(|s| {
        s.links.push(Link {
            a: 0,
            b: 1,
            ..s.links[0]
        })
    }); // Cycle.
    let mut grid = fueled(star(40, &[20, 40]));
    compare(&grid, &loads, &[1, 2]);
    grid.set_network(3, grid.spec().links[..1].to_vec());
    assert!(grid.allocate_star(&loads, &ReversePages, 1).is_none());
}

#[test]
fn shared_port_checks_do_not_hide_an_invalid_middle_load() {
    let grid = fueled(star(180, &[200]));
    let good: Vec<_> = (0..9).map(|i| request(i, 0)).collect();
    compare(&grid, &good, &[1, 4, 9]);
    for position in [1, 4, 7] {
        let reject = |change: fn(&mut LoadReq)| {
            let mut loads = good.clone();
            change(&mut loads[position]);
            for size in [3, 4, 9] {
                assert!(grid.allocate_star(&loads, &ReversePages, size).is_none());
            }
        };
        reject(|l| l.port.seq -= 1);
        reject(|l| l.demand += 1);
        reject(|l| l.port.width = 0);
        reject(|l| l.port.tier = 6);
        reject(|l| l.min_tier = 8);
        reject(|l| l.id += 1);
    }
}
