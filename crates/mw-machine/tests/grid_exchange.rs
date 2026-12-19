//! Compare temporary electrical connections with unconditional swaps and event dispatch.

mod common;
use common::*;
use mw_machine::*;
use mw_power::*;

struct Pages;

impl PageExecutor for Pages {
    fn for_each<T: Send, F: Fn(usize, &mut [T]) + Send + Sync>(
        &self,
        data: &mut [T],
        size: usize,
        visit: F,
    ) {
        for (i, page) in data.chunks_mut(size).enumerate().rev() {
            visit(i * size, page);
        }
    }
}

type Pair = [Plant; 2];

fn supply(power: Power, fuel: Option<Energy>) -> Pair {
    std::array::from_fn(|_| {
        let mut generator = source(power);
        if fuel.is_some() {
            generator.kind = SourceKind::Fuel;
        }
        let mut grid = Grid::new(GridSpec {
            nodes: 3,
            sources: vec![generator],
            links: (1..=2)
                .map(|b| Link {
                    a: 0,
                    b,
                    kind: LinkKind::Cable { rated_tier: 3 },
                    capacity: 200,
                })
                .collect(),
            ..Default::default()
        });
        if let Some(energy) = fuel {
            grid.add_fuel(0, energy);
        } else {
            grid.set_free_output(0, power);
        }
        Plant::new(grid, Box::new(FlowAllocator))
    })
}

fn loads(count: u32) -> Pair {
    let mut pair = supply(0, None);
    for p in &mut pair {
        for seq in 0..count {
            let mut m = machine(3, 1, seq, 10_000);
            m.set_node(1);
            m.input.insert(ORE, 10_000);
            m.set_order(stamp(), 100, 0).unwrap();
            p.add_machine(m);
        }
    }
    pair
}

fn bind([reference, actual]: &mut Pair, node: usize) {
    reference.machine_mut(0).set_node(node);
    actual.set_machine_node(0, node);
}

fn exchange([slow, fast]: &mut Pair, [a, b]: &mut Pair) {
    std::mem::swap(slow.grid_mut(), a.grid_mut());
    fast.exchange_grid(b);
}

fn check([slow, fast]: &Pair) {
    assert_eq!(slow.now_ms(), fast.now_ms());
    assert_eq!(slow.flows(), fast.flows());
    assert_eq!(slow.grid().fuel(0), fast.grid().fuel(0));
    for id in 0..slow.next_machine_id() {
        assert_eq!(slow.machine(id).capture(), fast.machine_state(id));
    }
}

// During the host tick the supplier advances its own clock on the spare grid.
// It returns the physical grid to its owner before the next invocation.
fn tick(load: &mut Pair, owner: &mut Pair, time: u64) -> ParallelStats {
    exchange(load, owner);
    load[0].advance_to(time).unwrap();
    let stats = load[1].advance_parallel(time, &Pages, 1).unwrap();
    for p in &mut *owner {
        p.advance_to(time).unwrap();
    }
    exchange(load, owner);
    check(load);
    check(owner);
    stats
}

#[test]
fn returning_the_same_grid_skips_dispatch_until_its_output_changes() {
    let mut load = loads(2);
    let mut owner = supply(40, None);
    bind(&mut load, 1);
    assert_eq!(tick(&mut load, &mut owner, 1).star_solves, 1);
    bind(&mut load, 1);
    let stats = tick(&mut load, &mut owner, 25_500);
    assert_eq!(stats.star_solves, 0);
    assert_eq!(stats.dense_steps, 1);
    for p in &mut owner {
        p.grid_mut().set_free_output(0, 0);
    }
    tick(&mut load, &mut owner, 30_000);
    assert_eq!(load[1].flows().source_out, [0]);
    assert_eq!(load[1].machine(0).energy_used(), 510_000);
    for p in &mut owner {
        p.grid_mut().set_free_output(0, 40);
    }
    tick(&mut load, &mut owner, 34_500);
    assert_eq!(load[1].machine(0).output.count(PLATE), 300);
}

#[test]
fn an_identically_wired_grid_cannot_inherit_the_other_sources_grants() {
    let mut load = loads(1);
    let mut live = supply(20, None);
    let mut dark = supply(20, None);
    for p in &mut dark {
        p.grid_mut().set_free_output(0, 0);
    }
    tick(&mut load, &mut live, 100);
    tick(&mut load, &mut dark, 500);
    assert_eq!(load[1].machine(0).energy_used(), 2_000);
    tick(&mut load, &mut live, 600);
    assert_eq!(load[1].machine(0).energy_used(), 4_000);
}

#[test]
fn two_parked_windows_keep_their_distinct_supply_limits() {
    let mut left = loads(2);
    let mut right = loads(2);
    for (pair, power) in [(&mut left, 20), (&mut right, 40)] {
        exchange(pair, &mut supply(power, None));
        pair[0].advance_to(1).unwrap();
        pair[1].advance_parallel(1, &Pages, 1).unwrap();
    }
    exchange(&mut left, &mut right);
    exchange(&mut left, &mut right);
    for pair in [&mut left, &mut right] {
        pair[0].advance_to(15_000).unwrap();
        let stats = pair[1].advance_parallel(15_000, &Pages, 1).unwrap();
        assert_eq!(stats.star_solves, 0);
        assert_eq!(stats.dense_steps, 1);
        check(pair);
    }
    assert_eq!(left[1].machine(1).energy_used(), 0);
    assert_eq!(right[1].machine(1).energy_used(), 300_000);
}

#[test]
fn a_second_factory_consumes_the_rest_of_the_borrowed_fuel() {
    for parallel in [false, true] {
        let mut first = loads(1);
        let mut second = loads(1);
        let mut owner = supply(20, Some(2_000));
        tick(&mut first, &mut owner, 30);
        assert_eq!(owner[1].grid().fuel(0), 1_400);
        exchange(&mut second, &mut owner);
        second[0].advance_to(70).unwrap();
        if parallel {
            second[1].advance_parallel(70, &Pages, 1).unwrap();
        } else {
            second[1].advance_to(70).unwrap();
        }
        exchange(&mut second, &mut owner);
        check(&second);
        assert_eq!(owner[1].grid().fuel(0), 0);
        // The old 100 ms deadline would allow 60 ms more on an exhausted source.
        tick(&mut first, &mut owner, 90);
        assert_eq!(first[1].machine(0).energy_used(), 600);
        assert_eq!(second[1].machine(0).energy_used(), 1_400);
    }
}

#[test]
fn moving_one_terminal_requires_a_fresh_branch_allocation() {
    let mut load = loads(2);
    let mut owner = supply(40, None);
    bind(&mut load, 1);
    tick(&mut load, &mut owner, 1);
    assert_eq!(load[1].flows().link_used, [40, 0]);
    bind(&mut load, 2);
    let stats = tick(&mut load, &mut owner, 500);
    assert_eq!(stats.star_solves, 1);
    assert_eq!(load[1].flows().link_used, [20, 20]);
}

#[test]
fn a_repeated_binding_overrides_both_kinds_of_direct_node_edit() {
    for handle in [false, true] {
        let mut load = loads(2);
        let mut owner = supply(40, None);
        bind(&mut load, 2);
        tick(&mut load, &mut owner, 500);
        if handle {
            let cell = load[1].machine_handle(0).unwrap().upgrade().unwrap();
            cell.write().unwrap().set_node(1);
        } else {
            load[1].machine_mut(0).set_node(1);
        }
        load[0].machine_mut(0).set_node(1);
        bind(&mut load, 2);
        tick(&mut load, &mut owner, 1_000);
        assert_eq!(load[1].flows().link_used, [20, 20]);
        assert_eq!(*load[0].machine(0), *load[1].machine(0));
    }
}

#[test]
fn released_handle_cannot_resurrect_a_cancelled_order_on_reconnection() {
    let mut load = loads(2);
    let mut owner = supply(20, None);
    tick(&mut load, &mut owner, 500);
    load[0].machine_mut(0).cancel_order();
    {
        let cell = load[1].machine_handle(0).unwrap().upgrade().unwrap();
        cell.write().unwrap().cancel_order();
    }
    tick(&mut load, &mut owner, 10_500);
    assert_eq!(load[1].machine(0).energy_used(), 200_000);
    assert_eq!(load[1].machine(1).energy_used(), 10_000);
}

#[test]
fn unchanged_terminal_list_is_rechecked_after_every_external_edit() {
    let [_, mut load] = loads(2);
    let [_, mut owner] = supply(40, None);
    let mut nodes: std::sync::Arc<[(usize, usize)]> = vec![(0, 1), (1, 2)].into();
    load.exchange_grid(&mut owner);
    load.bind_machine_nodes(&nodes);
    load.advance_parallel(1, &Pages, 2).unwrap();
    assert_eq!(load.flows().link_used, [20, 20]);

    load.bind_machine_nodes(&nodes);
    assert_eq!(load.advance_parallel(2, &Pages, 2).unwrap().star_solves, 0);
    load.set_machine_node(0, 2);
    load.bind_machine_nodes(&nodes);
    load.advance_parallel(3, &Pages, 2).unwrap();
    assert_eq!(load.flows().link_used, [20, 20]);
    load.machine_mut(1).set_node(1);
    load.bind_machine_nodes(&nodes);
    load.advance_parallel(4, &Pages, 2).unwrap();
    assert_eq!(load.flows().link_used, [20, 20]);

    let face = load.machine_handle(0).unwrap();
    face.upgrade().unwrap().write().unwrap().set_node(2);
    load.bind_machine_nodes(&nodes);
    drop(face);
    load.advance_parallel(5, &Pages, 2).unwrap();
    assert_eq!(load.flows().link_used, [20, 20]);

    load.bind_machine_nodes(&nodes);
    std::sync::Arc::make_mut(&mut nodes)[0].1 = 2;
    load.bind_machine_nodes(&nodes);
    load.advance_parallel(6, &Pages, 2).unwrap();
    assert_eq!(load.flows().link_used, [0, 40]);
}

#[test]
fn a_pending_ring_cut_survives_only_an_unchanged_grid_round_trip() {
    let (mut machines, mut host) = (loads(2), supply(200, None));
    for p in &mut machines {
        *p.grid_mut() = host[0].grid().clone();
        let mut link = p.grid().spec().links[0];
        link.a = 2;
        p.insert_cable(2, link).unwrap();
    }
    let advance = |pair: &mut Pair, time| {
        pair[0].advance_to(time).unwrap();
        let stats = pair[1].advance_parallel(time, &Pages, 1).unwrap();
        check(pair);
        stats.mesh_solves
    };
    assert_eq!(advance(&mut machines, 1), 1);
    for p in &mut machines {
        p.remove_cable(0).unwrap();
    }
    exchange(&mut machines, &mut host);
    exchange(&mut machines, &mut host);
    assert_eq!(advance(&mut machines, 2), 0);
    assert_eq!(machines[1].flows().link_used, [40, 40]);
    exchange(&mut machines, &mut host);
    for p in &mut host {
        p.remove_cable(1).unwrap();
    }
    exchange(&mut machines, &mut host);
    advance(&mut machines, 3);
    assert_eq!(machines[1].flows().source_out, [0]);
}
