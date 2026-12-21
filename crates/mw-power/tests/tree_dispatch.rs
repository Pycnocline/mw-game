//! Compare every scheduled decision with ordered, per-request residual routing.
#[allow(dead_code)]
mod common;
mod ranked_tree;
use common::*;
use mw_power::*;

struct Reverse;

impl PageExecutor for Reverse {
    fn for_each<T: Send, F: Fn(usize, &mut [T]) + Sync + Send>(
        &self,
        data: &mut [T],
        size: usize,
        f: F,
    ) {
        for (i, page) in data.chunks_mut(size).enumerate().rev() {
            f(i * size, page);
        }
    }
}

fn compare(plan: &mut ScheduledFlow, grid: &Grid, loads: &[LoadReq]) -> Allocation {
    let expected = FlowAllocator.allocate(&grid.allocation_input(loads));
    let result = plan.allocate(grid, &FlowAllocator, loads, &Reverse);
    assert_eq!(result, expected);
    result
}

fn powered(spec: GridSpec) -> Grid {
    let mut grid = Grid::new(spec);
    for i in 0..grid.spec().sources.len() {
        grid.set_free_output(i, grid.spec().sources[i].max_output);
    }
    grid
}

// A fork at 0, with 16 eight-node teeth beyond 2. The first two generators
// share a node but are drawn in reverse index order. Every tooth consumes
// exactly its local supply once the three generators on the fork are spent.
fn fork() -> (Grid, Vec<LoadReq>) {
    let mut spec = GridSpec {
        nodes: 131,
        links: vec![cable(1, 0, 0, 3), cable(0, 2, 0, 4)],
        sources: vec![
            free(1, 0, 1, 0, 1, 1),
            free(1, 0, 1, 1, 0, 2),
            free(2, 0, 1, 2, 1, 4),
        ],
        stores: vec![],
    };
    let mut loads = vec![
        load(0, 0, 0, 1, 8),
        load(1, 0, 0, 1, 3),
        load(2, 1, 0, 1, 4),
    ];
    loads[1].port.seq = loads[0].port.seq;
    for node in 3..spec.nodes {
        let prev = if node > 3 && (node - 3) % 8 == 0 {
            node - 8
        } else {
            node - 1
        };
        spec.links.push(cable(node, prev, 0, 8));
        spec.sources.push(free(node, 0, 1, node as u32, 3, 8));
        for _ in 0..8 {
            loads.push(load(loads.len(), node, 0, 1, 1));
        }
    }
    loads.push(load(loads.len(), 0, 0, 1, 1));
    (powered(spec), loads)
}

#[test]
fn last_cut_rollback_and_reverse_flow_survive_split_and_rejoin() {
    let (mut grid, loads) = fork();
    let mut plan = ScheduledFlow::default();
    let initial = compare(&mut plan, &grid, &loads);
    // The first request tried 3 + 4, then every later rank hit edge 1.
    // Its rollback frees the shared port and both branches for the retry.
    assert_eq!(initial.loads[0].wait, Wait::Link(1));
    assert_eq!(initial.loads[1].granted, 3);
    assert_eq!(initial.loads[2].granted, 4);
    assert_eq!(&initial.link_used[..2], &[1, 4]);
    assert_eq!(&initial.source_out[..3], &[1, 2, 4]);
    assert_eq!(initial.loads.last().unwrap().wait, Wait::SourceShort);

    let greedy = plan.allocate(&grid, &GreedyAllocator, &loads, &Reverse);
    assert_eq!(
        greedy,
        GreedyAllocator.allocate(&grid.allocation_input(&loads))
    );
    assert_eq!(greedy.loads[2].wait, Wait::Link(0));

    // Isolate only the last rank. A remote failure now follows the local cut.
    let last = grid.spec().links.len() - 1;
    let link = grid.remove_cable(last).unwrap();
    let split = compare(&mut plan, &grid, &loads);
    assert_eq!(split.loads[0].wait, Wait::NoPath);
    grid.set_free_output(130, 0);
    let inactive = compare(&mut plan, &grid, &loads);
    assert_eq!(inactive.loads[0].wait, Wait::Link(1));
    grid.insert_cable(last, link).unwrap();
    grid.set_free_output(130, 8);
    assert_eq!(compare(&mut plan, &grid, &loads), initial);
}

#[test]
fn tree_plan_is_discarded_for_cycles_and_valves() {
    let (mut grid, loads) = fork();
    let mut plan = ScheduledFlow::default();
    let initial = compare(&mut plan, &grid, &loads);
    // An extra path to 2 admits the original eight-unit request.
    let end = grid.spec().links.len();
    grid.insert_cable(end, cable(0, 2, 0, 1)).unwrap();
    let cycle = compare(&mut plan, &grid, &loads);
    assert_eq!(cycle.loads[0].granted, 8);
    assert_eq!(cycle.loads[1].wait, Wait::PortLimit);
    grid.remove_cable(end).unwrap();
    let nodes = grid.spec().nodes;
    let mut links = grid.spec().links.clone();
    let cable = links[0];
    links[0].kind = LinkKind::Diode;
    grid.set_network(nodes, links.clone());
    let directed = compare(&mut plan, &grid, &loads);
    assert_eq!(directed.loads[2].granted, 0);
    links[0] = cable;
    grid.set_network(nodes, links);
    assert_eq!(compare(&mut plan, &grid, &loads), initial);
}

#[test]
fn last_rank_can_contribute_without_overwriting_an_earlier_failure() {
    let (mut grid, mut loads) = fork();
    let mut plan = ScheduledFlow::default();
    // All remaining sources on the right go through two equal cuts in series.
    // The last rank is local and gives its entire unit without hitting a cut.
    grid.set_free_output(2, 0);
    grid.set_source_node(130, 0);
    grid.set_free_output(130, 1);
    let mut link = grid.remove_cable(2).unwrap();
    link.capacity = 4;
    grid.insert_cable(2, link).unwrap();
    loads[0].demand = 9;
    let tied = compare(&mut plan, &grid, &loads);
    assert_eq!(tied.loads[0].wait, Wait::Link(1));
    assert_eq!(tied.loads[1].granted, 3);

    // Keep the same link indices and endpoints. Only the second capacity changes.
    let mut link = grid.remove_cable(2).unwrap();
    link.capacity = 3;
    grid.insert_cable(2, link).unwrap();
    let changed = compare(&mut plan, &grid, &loads);
    assert_eq!(changed.loads[0].wait, Wait::Link(2));
    assert_eq!(changed.loads[1].granted, 3);
}

#[test]
fn charging_cannot_cancel_an_earlier_grant() {
    let (mut grid, mut loads) = fork();
    let mut plan = ScheduledFlow::default();
    loads[2].demand = 0;
    compare(&mut plan, &grid, &loads);
    grid.add_store(store(1, 0, 1, 1, 0, ChargeMode::Any));
    grid.add_store(store(3, 0, 1, 1, 0, ChargeMode::Any));
    grid.add_store(store(130, 0, 1, 1, 0, ChargeMode::FreeOnly));
    grid.set_stored(1, 1000);
    let result = compare(&mut plan, &grid, &loads);
    assert_eq!(result.store_out, [0, 10, 0]);
    assert_eq!(result.store_in[0], 0);
    assert!(result.store_in[2] > 0);
    assert_eq!(result.link_used[0], 3);
    grid.advance(&result, 1);
    compare(&mut plan, &grid, &loads);
    grid.set_stored(1, 0);
    grid.set_store_node(2, 2);
    compare(&mut plan, &grid, &loads);
}

fn comb(mut state: u32) -> (Grid, Vec<LoadReq>) {
    let mut draw = |limit: u32| {
        state = state.wrapping_mul(1664525).wrapping_add(1013904223);
        (state >> 8) % limit
    };
    let mut spec = GridSpec {
        nodes: 256,
        ..GridSpec::default()
    };
    for node in 1..spec.nodes {
        let prev = if node % 16 == 0 { node - 16 } else { node - 1 };
        let (a, b) = if draw(2) == 0 {
            (prev, node)
        } else {
            (node, prev)
        };
        spec.links.push(cable(a, b, 1, (1 + draw(21)).into()));
    }
    for i in 0..192 {
        let node = draw(256) as usize;
        spec.sources
            .push(free(node, 1, 1, i, draw(5) as u8, (5 + draw(41)).into()));
    }
    let loads = (0..1152)
        .map(|id| load(id, draw(256) as usize, 1, 1, (1 + draw(9)).into()))
        .collect();
    (powered(spec), loads)
}

#[test]
fn constrained_combs_preserve_priority_across_load_and_supply_edits() {
    let mut plan = ScheduledFlow::default();
    for seed in [11, 54, 187] {
        let (mut grid, mut loads) = comb(seed);
        let initial = compare(&mut plan, &grid, &loads);
        assert!(initial.loads.iter().any(|r| r.granted != 0));
        assert!(initial
            .loads
            .iter()
            .any(|r| matches!(r.wait, Wait::Link(_))));
        for i in (0..192).step_by(4) {
            grid.set_free_output(i, (i % 3) as Power);
        }
        let dimmed = compare(&mut plan, &grid, &loads);
        assert_ne!(dimmed.source_out, initial.source_out);
        loads.rotate_left(275);
        loads[0] = load(89, 0, 1, 1, 31);
        loads[1] = load(89, 0, 1, 2, 31);
        loads[2].port.node = usize::MAX;
        loads[3].min_tier = 2;
        let changed = compare(&mut plan, &grid, &loads);
        assert_eq!(changed.loads[1].wait, Wait::PortLimit);
        assert_eq!(changed.loads[2].wait, Wait::Status(TermStatus::NoSupply));
        assert_eq!(changed.loads[3].wait, Wait::Status(TermStatus::TierTooLow));
        grid.set_source_node(1, 255);
        grid.remove_cable(127).unwrap();
        compare(&mut plan, &grid, &loads);
    }
}

#[test]
fn rows_of_fuel_generators_share_a_capacity_limited_trunk() {
    // Each row starts at the trunk. Every generator feeds a machine two
    // cable nodes farther along the row, with surplus spilling across rows.
    const UNITS: usize = 1024;
    const ROW: usize = 32 * 3;
    let mut spec = GridSpec {
        nodes: UNITS * 3,
        ..GridSpec::default()
    };
    for node in 1..spec.nodes {
        let prev = if node % ROW == 0 {
            node - ROW
        } else {
            node - 1
        };
        spec.links.push(cable(prev, node, 0, 20));
    }
    let mut loads = Vec::new();
    for i in 0..UNITS {
        spec.sources.push(Source {
            kind: SourceKind::Fuel,
            ..free(3 * i, 0, 1, i as u32, 1, 10)
        });
        loads.push(load(i, 3 * i + 2, 0, 1, 3 + (i % 5) as Power));
    }
    let mut grid = Grid::new(spec);
    for i in 0..UNITS {
        grid.add_fuel(i, if i % 8 == 0 { 10 } else { 100 });
    }
    let mut plan = ScheduledFlow::default();
    let initial = compare(&mut plan, &grid, &loads);
    assert!(initial.loads.iter().all(|r| r.wait == Wait::None));
    assert!(initial.link_used.contains(&20));
    assert_eq!(grid.next_event_ms(&initial), Some(1));
    grid.advance(&initial, 1);
    let after = compare(&mut plan, &grid, &loads);
    assert_eq!(after.source_out[0], 0);
    assert_ne!(after.source_out, initial.source_out);
}
