//! Two generators, each able to supply just one machine. Their assignment
//! changes the route even when both machines receive the same power.

mod common;
use common::{machine, source, stamp, ORE, PLATE};
use mw_machine::{ParallelStats, Plant};
use mw_power::{
    AllocInput, Allocation, Allocator, FlowAllocator, Grid, GridSpec, Link, LinkKind, PageExecutor,
    SourceKind, Wait,
};

struct Reference;
impl Allocator for Reference {
    fn allocate(&self, input: &AllocInput) -> Allocation {
        FlowAllocator.allocate(input)
    }
}

struct Reverse;
impl PageExecutor for Reverse {
    fn for_each<T: Send, F: Fn(usize, &mut [T]) + Sync + Send>(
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

// Ring order: A, machine 0, cable, B, machine 1, cable.
// Equal-priority A always serves the first request; B serves the second.
const NORMAL: [u64; 6] = [20, 0, 0, 20, 0, 0];
const SWAPPED: [u64; 6] = [0, 20, 20, 0, 20, 20];

fn build(policy: impl Allocator + 'static, durations: [u64; 2], fuel_ms: u64) -> Plant {
    let mut a = source(20);
    a.kind = SourceKind::Fuel;
    let mut b = source(20);
    b.port.node = 3;
    b.port.seq = 1;
    let mut grid = Grid::new(GridSpec {
        nodes: 6,
        sources: vec![a, b],
        stores: vec![],
        links: (0..6)
            .map(|i| Link {
                a: i,
                b: (i + 1) % 6,
                capacity: 100,
                kind: LinkKind::Cable { rated_tier: 3 },
            })
            .collect(),
    });
    grid.add_fuel(0, fuel_ms * 20);
    grid.set_free_output(1, 20);
    let mut plant = Plant::new(grid, Box::new(policy));
    for (i, duration) in durations.into_iter().enumerate() {
        let mut press = machine(3, 1, i as u32, 100_000);
        press.set_node(1 + 3 * i);
        press.input.insert(ORE, 10_000);
        let mut recipe = stamp();
        recipe.modes[0].duration_ms = duration;
        press.set_order(recipe, 100, 0).unwrap();
        plant.add_machine(press);
    }
    plant
}

struct Pair {
    reference: Plant,
    fast: Plant,
}

impl Pair {
    fn new(durations: [u64; 2], fuel_ms: u64) -> Self {
        Self {
            reference: build(Reference, durations, fuel_ms),
            fast: build(FlowAllocator, durations, fuel_ms),
        }
    }

    fn check(&mut self, now: u64) -> ParallelStats {
        self.reference.advance_to(now).unwrap();
        let stats = self.fast.advance_parallel(now, &Reverse, 1).unwrap();
        let (a, b) = (&self.fast, &self.reference);
        assert_eq!(a.now_ms(), now);
        assert_eq!(a.grid().fuel(0), b.grid().fuel(0));
        assert_eq!(a.grid().spec().links, b.grid().spec().links);
        assert_eq!(a.flows(), b.flows(), "allocation at {now} ms");
        assert_eq!(
            a.production_snapshot_parallel(ORE, PLATE, &Reverse, 1),
            b.production_snapshot(ORE, PLATE)
        );
        for i in 0..2 {
            assert_eq!(
                a.machine_state(i),
                b.machine_state(i),
                "machine {i} at {now} ms"
            );
        }
        stats
    }
}

#[test]
fn staggered_renewals_change_the_source_order_at_completion() {
    let mut p = Pair::new([73, 97], 1_000);
    assert_eq!(p.check(72).fallback_solves, 1);
    assert_eq!(p.fast.flows().link_used, NORMAL);
    // Machine 1 is still running when machine 0 asks to start its second batch.
    p.check(73);
    assert_eq!(p.fast.flows().source_out, [20, 20]);
    assert_eq!(p.fast.flows().link_used, SWAPPED);
    assert_eq!(p.fast.machine_state(0).next_seq, 2);
    assert_eq!(p.fast.machine_state(1).batches[0].progress_ms, 73);
    p.check(74);
    assert_eq!(p.fast.flows().link_used, NORMAL);
    p.check(97);
    p.check(146);
    assert_eq!(p.fast.flows().link_used, SWAPPED);
}

#[test]
fn a_running_machine_precedes_a_new_request_even_at_equal_phase() {
    let mut p = Pair::new([73, 73], 1_000);
    for plant in [&mut p.reference, &mut p.fast] {
        assert_eq!(plant.machine_mut(0).input.extract(ORE, 10_000), 10_000);
    }
    p.check(0);
    assert_eq!(p.fast.machine_state(1).next_seq, 1);
    for plant in [&mut p.reference, &mut p.fast] {
        plant.machine_mut(0).input.insert(ORE, 10_000);
    }
    // At the same millisecond both batches have zero progress. Machine 1 was
    // admitted first and must still get source A before machine 0 can start.
    assert_eq!(p.check(0).fallback_solves, 1);
    assert_eq!(p.fast.flows().link_used, SWAPPED);
    p.check(1);
    assert_eq!(p.fast.flows().link_used, NORMAL);
}

#[test]
fn fuel_runs_out_with_a_cable_missing_then_reconnects_at_the_refill_time() {
    for pause in [0, 8] {
        let mut p = Pair::new([73, 73], 51);
        assert_eq!(p.check(1).mesh_solves, 1);
        let mut links = p.reference.grid().spec().links.clone();
        let cable = links.remove(0);
        p.reference.grid_mut().set_network(6, links);
        assert_eq!(p.fast.remove_cable(0).unwrap(), cable);
        assert_eq!(p.check(50).mesh_solves, 0);
        assert_eq!(p.fast.grid().fuel(0), 20);
        // The two paths oppose each other on the old edge 3.
        assert_eq!(p.fast.flows().link_used, [20, 20, 0, 20, 20]);
        p.check(51);
        assert_eq!(p.fast.grid().fuel(0), 0);
        assert_eq!(p.fast.flows().source_out, [0, 20]);
        assert_eq!(p.fast.flows().loads[1].wait, Wait::SourceShort);
        assert_eq!(p.fast.flows().link_used, [20, 20, 0, 0, 0]);
        let now = 51 + pause;
        p.check(now);
        assert_eq!(p.fast.machine_state(0).energy_used, now * 20);
        assert_eq!(p.fast.machine_state(1).energy_used, 51 * 20);
        assert_eq!(p.fast.machine_state(1).batches[0].progress_ms, 51);
        let mut restored = p.reference.grid().spec().links.clone();
        restored.insert(0, cable);
        p.reference.grid_mut().set_network(6, restored);
        p.fast.insert_cable(0, cable).unwrap();
        for plant in [&mut p.reference, &mut p.fast] {
            plant.grid_mut().add_fuel(0, 500 * 20);
        }
        p.check(now);
        assert_eq!(p.fast.flows().link_used, NORMAL);
        assert_eq!(p.fast.grid().fuel(0), 500 * 20);
        p.check(73);
        assert_eq!(
            p.fast.flows().link_used,
            if pause == 0 { NORMAL } else { SWAPPED }
        );
        p.check(73 + pause);
        p.check(200);
        assert_eq!(p.fast.machine_state(1).energy_used, (200 - pause) * 20);
    }
}
