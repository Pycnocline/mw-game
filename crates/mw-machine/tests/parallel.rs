//! Offline settlement must match the original event loop, including the final solve.

mod common;
mod limits;
use common::*;
use mw_machine::*;
use mw_power::*;

// Make accidental reliance on the executor's scheduling order observable.
struct Reverse;

impl PageExecutor for Reverse {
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

#[derive(Clone, Copy)]
enum Case {
    Star,
    Fuel(Energy),
    MultiSlot,
    Pump,
    Triangle,
    Islands,
}

fn recipe(period: u64) -> Recipe {
    let mut r = stamp();
    r.modes[0].duration_ms = period;
    r
}

fn build(periods: &[u64], supply: Power, case: Case) -> Plant {
    let cable = |a, b| Link {
        a,
        b,
        kind: LinkKind::Cable { rated_tier: 3 },
        capacity: 40,
    };
    let mut spec = GridSpec {
        nodes: periods.len() + 1,
        links: (1..=periods.len()).map(|b| cable(0, b)).collect(),
        sources: vec![source(supply)],
        ..Default::default()
    };
    match case {
        Case::Fuel(_) => spec.sources[0].kind = SourceKind::Fuel,
        Case::Triangle => spec.links.push(cable(1, 2)),
        Case::Islands => {
            let mut other = source(20);
            other.port.node = spec.nodes;
            spec.links[1].a = spec.nodes;
            spec.nodes += 1;
            spec.sources.push(other);
        }
        _ => {}
    }
    let mut grid = Grid::new(spec);
    match case {
        Case::Fuel(energy) => grid.add_fuel(0, energy),
        _ => grid.set_free_output(0, supply),
    }
    if matches!(case, Case::Islands) {
        grid.set_free_output(1, 20);
    }
    let mut p = Plant::new(grid, Box::new(FlowAllocator));
    if matches!(case, Case::Pump) {
        p.add_client(Box::new(Pump));
    }
    for (i, &period) in periods.iter().enumerate() {
        let slots = if matches!(case, Case::MultiSlot) {
            2
        } else {
            1
        };
        let mut m = machine(3, slots, i as u32, 100_000);
        m.set_node(i + 1);
        m.input.insert(ORE, 100_000);
        m.set_order(recipe(period), 1000, 0).unwrap();
        p.add_machine(m);
    }
    p
}

fn same(a: &Plant, b: &Plant) {
    assert_eq!(a.now_ms(), b.now_ms());
    assert_eq!(a.flows(), b.flows());
    for i in 0..a.grid().spec().sources.len() {
        assert_eq!(a.grid().fuel(i), b.grid().fuel(i));
    }
    assert_eq!(a.next_machine_id(), b.next_machine_id());
    for i in 0..a.next_machine_id() {
        assert_eq!(
            *a.machine(i),
            *b.machine(i),
            "machine {i} at {}",
            a.now_ms()
        );
    }
}

fn compare([slow, fast]: &mut [Plant; 2], target: u64, size: usize) -> ParallelStats {
    slow.advance_to(target).unwrap();
    let stats = fast.advance_parallel(target, &Reverse, size).unwrap();
    same(slow, fast);
    stats
}

#[test]
fn full_and_rationed_stars_skip_whole_cycles_across_page_boundaries() {
    for supply in [60, 100] {
        for size in [1, 2, 8] {
            let mut pair = std::array::from_fn(|_| build(&[1000; 5], supply, Case::Star));
            let stats = compare(&mut pair, 25_500, size);
            assert!(stats.star_solves > 0);
            assert!(stats.skipped_ms >= 2000);
            let p = &pair[1];
            assert_eq!(p.flows().source_out, [supply]);
            for i in 0..5 {
                let m = p.machine(i);
                if i < (supply / 20) as usize {
                    assert_eq!(m.output.count(PLATE), 2500);
                    assert_eq!(m.output.reserved(PLATE), 100);
                    assert_eq!(m.input.count(ORE), 97_400);
                    assert_eq!(m.batches()[0].progress_ms, 500);
                    assert_eq!(m.energy_used(), 510_000);
                } else {
                    assert_eq!(m.input.count(ORE), 100_000);
                    assert!(m.batches().is_empty());
                    assert_eq!(m.energy_used(), 0);
                }
            }
        }
    }
}

#[test]
fn mixed_periods_keep_phase_across_cuts_and_resource_limits() {
    let build_line = || {
        let mut p = build(&[700, 1100, 900, 513], 60, Case::Star);
        p.machine_mut(0).input.extract(ORE, 99_300);
        p.machine_mut(1).output.insert(PLATE, 99_200);
        p
    };
    let mut whole = build_line();
    whole.advance_to(25_053).unwrap();
    let mut pair = [build_line(), build_line()];
    for (end, size) in [
        (0, 2),
        (123, 1),
        (1100, 3),
        (4900, 2),
        (8801, 8),
        (25_053, 1),
    ] {
        compare(&mut pair, end, size);
    }
    same(&whole, &pair[1]);
    assert_eq!(whole.machine(0).output.count(PLATE), 700);
    assert_eq!(whole.machine(1).output.count(PLATE), 100_000);
    assert_eq!(whole.machine(3).energy_used(), (25_053 - 4900) * 20);
}

#[test]
fn in_flight_work_precedes_new_starts_and_survives_outage_and_reorder() {
    let mut pair = std::array::from_fn(|_| build(&[700, 1000], 20, Case::Star));
    for p in &mut pair {
        p.machine_mut(0).cancel_order();
    }
    compare(&mut pair, 350, 1);
    for p in &mut pair {
        p.machine_mut(0).set_order(recipe(700), 20, 0).unwrap();
    }
    compare(&mut pair, 999, 1);
    assert_eq!(pair[1].machine(0).input.count(ORE), 100_000);
    assert_eq!(pair[1].machine(1).batches()[0].progress_ms, 999);
    compare(&mut pair, 1200, 2);
    for p in &mut pair {
        p.grid_mut().set_free_output(0, 0);
        let mut other = recipe(500);
        other.id = 2;
        other.outputs = vec![(DUST, 50)];
        p.machine_mut(0).set_order(other, 2, 0).unwrap();
    }
    compare(&mut pair, 1850, 1);
    assert_eq!(pair[1].machine(0).batches()[0].progress_ms, 200);
    for p in &mut pair {
        p.grid_mut().set_free_output(0, 20);
    }
    compare(&mut pair, 3350, 1);
    assert_eq!(pair[1].machine(0).output.count(PLATE), 100);
    assert_eq!(pair[1].machine(0).output.count(DUST), 100);
    assert_eq!(pair[1].machine(1).batches()[0].progress_ms, 0);
}

#[test]
fn brownout_rotates_power_to_the_next_unfinished_batch() {
    let mut pair = std::array::from_fn(|_| build(&[700, 1100, 900], 60, Case::Star));
    compare(&mut pair, 350, 2);
    for p in &mut pair {
        p.grid_mut().set_free_output(0, 20);
    }
    // After #0 finishes at 700, #1 runs until 1450 and #2 until 2000.
    compare(&mut pair, 1999, 1);
    assert_eq!(pair[1].machine(2).batches()[0].progress_ms, 899);
    assert_eq!(pair[1].machine(0).input.count(ORE), 99_900);
    compare(&mut pair, 2000, 2);
    assert_eq!(pair[1].machine(0).batches()[0].progress_ms, 0);
    assert_eq!(pair[1].flows().link_used, [20, 0, 0]);
}

#[test]
fn fuel_remainder_powers_exactly_one_more_machine_millisecond() {
    let start = 40 * 2350 + 27;
    let mut pair = std::array::from_fn(|_| build(&[400; 2], 40, Case::Fuel(start)));
    for target in [2349, 2350, 2351, 9000] {
        compare(&mut pair, target, 1);
    }
    assert_eq!(pair[1].grid().fuel(0), 7);
    assert_eq!(pair[1].machine(0).energy_used(), 2351 * 20);
    assert_eq!(pair[1].machine(1).energy_used(), 2350 * 20);
}

struct Pump;

impl PowerClient for Pump {
    fn requests(&self, now: u64) -> Vec<LoadReq> {
        if now >= 350 {
            return vec![];
        }
        vec![LoadReq {
            id: 0,
            port: Port {
                tier: 3,
                ..port(1, 99)
            },
            min_tier: 0,
            demand: 20,
        }]
    }

    fn next_event_ms(&self, now: u64) -> Option<u64> {
        (now < 350).then_some(350)
    }

    fn step(&mut self, _: u64, _: &[Power]) {}
}

#[test]
fn unsupported_plants_preserve_client_events_and_network_boundaries() {
    for case in [Case::Pump, Case::MultiSlot] {
        let mut pair = std::array::from_fn(|_| build(&[1000; 3], 40, case));
        let stats = compare(&mut pair, 7351, 2);
        assert!(stats.fallback_solves > 0);
        assert_eq!(stats.skipped_ms, 0);
        if matches!(case, Case::Pump) {
            assert_eq!(pair[1].machine(1).energy_used(), 7001 * 20);
        }
    }
}

#[test]
fn invalid_calls_do_not_start_or_move_work() {
    let mut pair = std::array::from_fn(|_| build(&[1000; 2], 40, Case::Star));
    assert!(pair[1].advance_parallel(5000, &Reverse, 0).is_err());
    same(&pair[0], &pair[1]);
    compare(&mut pair, 555, 2);
    assert!(pair[1].advance_parallel(554, &Reverse, 1).is_err());
    same(&pair[0], &pair[1]);
}

#[test]
fn independent_grids_keep_distinct_periods_and_power() {
    let mut pair = std::array::from_fn(|_| build(&[997, 1003, 851], 40, Case::Islands));
    let stats = compare(&mut pair, 4501, 2);
    assert_eq!(stats.radial_solves, 1);
    assert!(stats.skipped_ms > 3000);
    assert_eq!(pair[1].flows().source_out, [40, 20]);
    for p in &mut pair {
        p.grid_mut().set_free_output(1, 0);
    }
    compare(&mut pair, 7000, 1);
    assert_eq!(pair[1].machine(1).energy_used(), 4501 * 20);
}

#[test]
fn supply_limited_triangle_grants_only_the_first_two_loads() {
    let mut pair = std::array::from_fn(|_| build(&[1000; 3], 40, Case::Triangle));
    let stats = compare(&mut pair, 7351, 2);
    assert_eq!((stats.mesh_solves, stats.fallback_solves), (1, 0));
    assert_eq!(pair[1].flows().link_used, [20, 20, 0, 0]);
}
