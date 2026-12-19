//! Compare local cable edits with full network replacement and event-by-event dispatch.
mod common;

use common::*;
use mw_machine::{ParallelStats, Plant};
use mw_power::*;

struct Reverse;

impl PageExecutor for Reverse {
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

fn cable(a: usize, b: usize) -> Link {
    Link {
        a,
        b,
        kind: LinkKind::Cable { rated_tier: 3 },
        capacity: 1_080,
    }
}

fn ring(nodes: usize) -> Vec<Link> {
    (0..nodes).map(|a| cable(a, (a + 1) % nodes)).collect()
}

fn build(nodes: usize, links: Vec<Link>, power: u64, policy: impl Allocator + 'static) -> Plant {
    let mut grid = Grid::new(GridSpec {
        nodes,
        links,
        sources: vec![source(1_080)],
        stores: vec![],
    });
    grid.set_free_output(0, power);
    let mut plant = Plant::new(grid, Box::new(policy));
    let mut recipe = stamp();
    recipe.modes[0].duration_ms = 73;
    for id in 0..nodes {
        let mut m = machine(3, 1, id as u32 + 1, 100_000);
        m.set_node(id);
        m.input.insert(ORE, 100_000);
        m.set_order(recipe.clone(), 1_000, 0).unwrap();
        plant.add_machine(m);
    }
    plant
}

struct Pair {
    reference: Plant,
    actual: Plant,
}

impl Pair {
    fn new(nodes: usize, links: Vec<Link>, power: u64) -> Self {
        Self {
            reference: build(nodes, links.clone(), power, StarOnly),
            actual: build(nodes, links, power, FlowAllocator),
        }
    }

    fn remove(&mut self, i: usize) -> Link {
        let spec = self.reference.grid().spec();
        let (nodes, mut links) = (spec.nodes, spec.links.clone());
        let removed = links.remove(i);
        self.reference.grid_mut().set_network(nodes, links);
        assert_eq!(self.actual.remove_cable(i).unwrap(), removed);
        removed
    }

    fn insert(&mut self, i: usize, link: Link) {
        let spec = self.reference.grid().spec();
        let (nodes, mut links) = (spec.nodes, spec.links.clone());
        links.insert(i, link);
        self.reference.grid_mut().set_network(nodes, links);
        self.actual.insert_cable(i, link).unwrap();
    }

    fn check(&mut self, time: u64) -> ParallelStats {
        let (slow, fast) = (&mut self.reference, &mut self.actual);
        slow.advance_to(time).unwrap();
        let stats = fast.advance_parallel(time, &Reverse, 5).unwrap();
        assert_eq!(fast.now_ms(), time);
        assert_eq!(fast.grid().fuel(0), slow.grid().fuel(0));
        assert_eq!(fast.grid().spec().links, slow.grid().spec().links);
        let (a, b) = (fast.grid().topology(), slow.grid().topology());
        assert_eq!(a.segment_of, b.segment_of);
        assert_eq!(a.segment_tier, b.segment_tier);
        assert_eq!(a.source_status, b.source_status);
        assert_eq!(fast.flows(), slow.flows(), "allocation at {time}");
        let rows = slow.production_snapshot(ORE, PLATE);
        assert_eq!(
            fast.production_snapshot_parallel(ORE, PLATE, &Reverse, 3),
            rows
        );
        for row in rows.iter() {
            assert_eq!(fast.machine_state(row.id), slow.machine_state(row.id));
        }
        stats
    }
}

#[test]
fn repeated_cuts_preserve_grants_across_completions_and_even_distance_ties() {
    const N: usize = 36;
    for power in [720, 540] {
        let mut pair = Pair::new(N, ring(N), power);
        assert_eq!(pair.check(1).mesh_solves, 1);
        for round in 0..N {
            let i = (17 * round + 3) % N;
            let old = pair.remove(i);
            let time = 100 * round as u64;
            let open = pair.check(time + 51);
            pair.insert(i, old);
            let closed = pair.check(time + 101);
            for stats in [open, closed] {
                assert_eq!(stats.mesh_solves + stats.radial_solves, 0);
                assert_eq!(stats.star_solves + stats.fallback_solves, 0);
            }
            assert_eq!(pair.actual.flows().source_out, [power]);
        }
    }
}

#[test]
fn cut_that_would_overload_the_remaining_route_revokes_grants() {
    let mut links = ring(6);
    links[0].capacity = 60;
    let mut pair = Pair::new(6, links, 120);
    assert_eq!(pair.check(1).mesh_solves, 1);
    let edge = pair.remove(5);
    assert!(pair.check(20).fallback_solves > 0);
    assert_eq!(pair.actual.flows().source_out, [80]);
    pair.insert(5, edge);
    pair.check(300);
}

#[test]
fn shortest_path_tie_follows_first_edge_at_the_load_after_reordering() {
    let mut pair = Pair::new(6, ring(6), 120);
    pair.check(5);
    // Node 3 can reach source 0 in three hops on either side. Edge 2 wins.
    assert_eq!(pair.actual.flows().link_used, [60, 40, 20, 0, 20, 40]);
    pair.remove(0);
    pair.check(5);
    assert_eq!(pair.actual.flows().link_used, [20, 40, 60, 80, 100]);
    pair.insert(0, cable(0, 1));
    pair.remove(2);
    pair.insert(5, cable(3, 2));
    pair.check(5);
    // Same physical connections. Now edge 3 precedes the reinserted edge.
    assert_eq!(pair.actual.flows().link_used, [40, 20, 20, 40, 60, 0]);
    pair.check(73);
}

#[test]
fn second_cut_islands_and_changed_endpoints_require_new_decisions() {
    let mut pair = Pair::new(9, ring(9), 180);
    pair.check(7);
    let edge = pair.remove(3);
    pair.check(17);
    let other = pair.remove(6);
    pair.check(31);
    assert_eq!(pair.actual.flows().source_out, [100]);
    pair.insert(6, other);
    pair.check(43);
    // The edge count returns to nine but this is a smaller loop with branches.
    pair.insert(3, cable(2, 6));
    pair.check(73);
    pair.remove(3);
    pair.insert(
        3,
        Link {
            capacity: 5,
            ..edge
        },
    );
    pair.check(143);
    pair.remove(8);
    pair.check(149);
    assert_eq!(pair.actual.flows().source_out, [80]);
    pair.insert(8, cable(8, 0));
    pair.check(500);
}

#[test]
fn branches_changed_ports_and_sparse_ids_do_not_reuse_stale_grants() {
    let mut links = ring(5);
    links.extend([cable(6, 5), cable(2, 5), cable(6, 7), cable(3, 8)]);
    let mut pair = Pair::new(9, links, 180);
    pair.check(3);
    let cut = pair.remove(4);
    pair.check(73);
    pair.actual.set_machine_node(1, 6);
    pair.reference.machine_mut(1).set_node(6);
    pair.insert(4, cut);
    pair.check(91);
    for p in [&mut pair.actual, &mut pair.reference] {
        p.grid_mut().set_source_node(0, 7);
        p.grid_mut().set_free_output(0, 143);
    }
    pair.check(168);
    let branch = pair.remove(6);
    pair.check(172);
    pair.insert(6, branch);
    pair.check(301);
    assert_eq!(
        pair.actual.remove_machine(2),
        pair.reference.remove_machine(2)
    );
    pair.remove(0);
    pair.check(451);
    pair.insert(0, cable(1, 0));
    pair.check(500);
}

#[test]
fn rejected_edits_are_atomic_and_self_loop_cannot_restore_connectivity() {
    let mut pair = Pair::new(8, ring(8), 160);
    pair.check(19);
    let p = &mut pair.actual;
    let granted = p.flows().clone();
    assert!(p.remove_cable(8).is_err());
    assert!(p.insert_cable(9, cable(0, 1)).is_err());
    assert!(p.insert_cable(3, cable(0, 8)).is_err());
    assert!(p.insert_cable(3, cable(usize::MAX, 1)).is_err());
    let transformer = Link {
        kind: LinkKind::Transformer { high_tier: 3 },
        ..cable(2, 3)
    };
    assert!(p.insert_cable(0, transformer).is_err());
    assert_eq!(p.grid().spec().links, ring(8));
    assert_eq!(p.flows(), &granted);
    pair.check(29);
    pair.remove(7);
    pair.insert(7, cable(2, 2));
    pair.check(37);
    pair.remove(4);
    pair.check(87);
    assert_eq!(pair.actual.flows().source_out, [100]);
}

// Force the reference through ordinary FlowAllocator dispatch with no mesh shortcuts.
struct StarOnly;
impl Allocator for StarOnly {
    fn supports_flow_windows(&self) -> bool {
        true
    }

    fn supports_mesh_windows(&self) -> bool {
        false
    }

    fn allocate(&self, input: &AllocInput) -> Allocation {
        FlowAllocator.allocate(input)
    }
}

#[test]
fn old_star_opt_in_does_not_imply_ring_equivalence() {
    let mut p = build(6, ring(6), 120, StarOnly);
    let stats = p.advance_parallel(90, &Reverse, 2).unwrap();
    assert_eq!(stats.mesh_solves, 0);
    assert_eq!(stats.fallback_solves, 1);
}

#[test]
fn reconnecting_never_extends_the_fuel_deadline() {
    let mut pair = Pair::new(6, ring(6), 120);
    for plant in [&mut pair.reference, &mut pair.actual] {
        let mut spec = plant.grid().spec().clone();
        spec.sources[0].kind = SourceKind::Fuel;
        let mut grid = Grid::new(spec);
        grid.add_fuel(0, 101 * 120 + 19);
        *plant.grid_mut() = grid;
    }
    pair.check(1);
    let link = pair.remove(4);
    pair.check(100);
    pair.insert(4, link);
    pair.check(101);
    assert_eq!(pair.actual.grid().fuel(0), 19);
    assert_eq!(pair.actual.flows().source_out, [0]);
    pair.actual.grid_mut().add_fuel(0, 1);
    pair.reference.grid_mut().add_fuel(0, 1);
    pair.check(101);
    assert_eq!(pair.actual.flows().source_out, [20]);
    pair.check(102);
    assert_eq!(pair.actual.grid().fuel(0), 0);
}
