//! Compare the native production view and save export with the event driver.

mod common;
use common::*;
use mw_machine::*;
use mw_power::*;
use std::borrow::Cow;

const COUNT: usize = 68;
const LIMIT: usize = 51;

struct Pages;

impl PageExecutor for Pages {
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

fn recipe() -> Recipe {
    let mut r = stamp();
    r.modes[0].duration_ms = 100;
    r
}

fn press(id: usize) -> Machine {
    let i = id as u32;
    let mut m = machine(3, 1, i, 10_000);
    m.set_node(1 + id % 2);
    m.input.insert(ORE, 5000 + i);
    m.input.insert(STONE, 3000 + i);
    m.output.insert(PLATE, 100 + i);
    m.output.insert(DUST, 500 + i);
    m.set_order(recipe(), 30 + id as u64, 0).unwrap();
    // Even machines waiting for power have nonzero counters and prior output.
    let mut saved = m.capture();
    saved.next_seq = 10 + id as u64;
    saved.energy_used = 317 * id as u64;
    m.restore(saved);
    m
}

fn line(powered: usize) -> Plant {
    let mut generator = source(COUNT as u64 * 20);
    generator.port.width = 8;
    let mut grid = Grid::new(GridSpec {
        nodes: 3,
        sources: vec![generator],
        links: (1..=2)
            .map(|b| Link {
                a: 0,
                b,
                kind: LinkKind::Cable { rated_tier: 3 },
                capacity: 2000,
            })
            .collect(),
        ..Default::default()
    });
    grid.set_free_output(0, powered as u64 * 20);
    let mut p = Plant::new(grid, Box::new(FlowAllocator));
    for id in 0..COUNT {
        p.add_machine(press(id));
    }
    p
}

fn advance([slow, fast]: &mut [Plant; 2], times: &[u64]) {
    slow.advance_to(*times.last().unwrap()).unwrap();
    for &time in times {
        fast.advance_parallel(time, &Pages, 17).unwrap();
    }
    assert_eq!(slow.now_ms(), fast.now_ms());
    assert_eq!(slow.flows(), fast.flows());
}

fn snapshot(
    [slow, fast]: &[Plant; 2],
    ids: impl IntoIterator<Item = usize>,
    input: ItemId,
    output: ItemId,
) -> bool {
    let rows: Cow<'_, [ProductionRow]> = fast.production_snapshot(input, output);
    let parallel = fast.production_snapshot_parallel(input, output, &Pages, 17);
    assert_eq!(parallel, rows);
    assert_eq!(
        matches!(parallel, Cow::Borrowed(_)),
        matches!(rows, Cow::Borrowed(_))
    );
    let mut iter = rows.iter();
    for id in ids {
        let row = iter.next().expect("missing machine");
        let m = slow.machine(id);
        assert_eq!(row.id, id);
        assert_eq!(row.energy_used, m.energy_used(), "energy at {id}");
        assert_eq!(row.input, m.input.count(input), "stock at {id}");
        assert_eq!(row.output, m.output.count(output), "output at {id}");
        assert_eq!(
            row.remaining_batches,
            m.remaining_batches(),
            "order at {id}"
        );
        assert_eq!(row.next_seq, m.capture().next_seq, "sequence at {id}");
    }
    assert!(iter.next().is_none());
    matches!(rows, Cow::Borrowed(_))
}

fn saves([slow, fast]: &[Plant; 2], ids: impl Iterator<Item = usize> + Clone) {
    // Export the whole save before any legacy read can refresh a machine.
    for id in ids.clone() {
        assert_eq!(
            fast.machine_state(id),
            slow.machine(id).capture(),
            "save {id}"
        );
    }
    for id in ids {
        assert_eq!(fast.machine_state(id), fast.machine(id).capture());
        assert_eq!(*fast.machine(id), *slow.machine(id));
    }
}

#[test]
fn cold_and_unobserved_warm_steps_borrow_all_rows_including_the_denied_tail() {
    for powered in [COUNT, LIMIT] {
        let mut pair = std::array::from_fn(|_| line(powered));
        advance(&mut pair, &[1]);
        assert!(snapshot(&pair, 0..COUNT, ORE, PLATE));
        saves(&pair, 0..COUNT);

        advance(&mut pair, &[37, 100, 900, 1237]);
        assert!(snapshot(&pair, 0..COUNT, ORE, PLATE));
        saves(&pair, 0..COUNT);
        advance(&mut pair, &[1400, 1717]);
        assert!(snapshot(&pair, 0..COUNT, ORE, PLATE));
        saves(&pair, 0..COUNT);
    }
}

#[test]
fn querying_other_items_preserves_pending_updates_and_unrelated_slots() {
    let mut pair = std::array::from_fn(|_| line(LIMIT));
    advance(&mut pair, &[15, 900, 1001]);
    for (input, output) in [(STONE, PLATE), (ORE, DUST), (STONE, DUST), (0, 0)] {
        assert!(!snapshot(&pair, 0..COUNT, input, output));
    }
    advance(&mut pair, &[1371]);
    assert!(snapshot(&pair, 0..COUNT, ORE, PLATE));
    saves(&pair, 0..COUNT);
}

#[test]
fn changed_recipe_on_either_side_of_the_power_cut_uses_the_requested_items() {
    for id in [LIMIT - 1, LIMIT] {
        let mut pair = std::array::from_fn(|_| line(LIMIT));
        let mut other = recipe();
        other.id = 2;
        other.inputs = vec![(STONE, 50)];
        other.outputs = vec![(DUST, 20)];
        for p in &mut pair {
            p.machine_mut(id).set_order(other.clone(), 40, 0).unwrap();
        }
        advance(&mut pair, &[5, 163, 811]);
        let borrowed = snapshot(&pair, 0..COUNT, ORE, PLATE);
        if id < LIMIT {
            assert!(!borrowed);
        }
        assert!(!snapshot(&pair, 0..COUNT, STONE, DUST));
        saves(&pair, 0..COUNT);
    }
}

#[test]
fn live_handles_and_dropped_edits_override_the_cached_view() {
    let mut pair = std::array::from_fn(|_| line(LIMIT));
    advance(&mut pair, &[1, 211, 722]);
    let previous = pair[1].production_snapshot(ORE, PLATE);
    let before = previous[3].output;
    let faces = [3, LIMIT + 1].map(|id| pair[1].machine_handle(id).unwrap());
    assert!(!snapshot(&pair, 0..COUNT, ORE, PLATE));
    let edit = |m: &mut Machine| {
        m.input.insert(ORE, 57);
        m.output.extract(PLATE, 73);
    };
    for face in &faces {
        edit(&mut face.upgrade().unwrap().write().unwrap());
    }
    assert_eq!(previous[3].output, before);
    drop(previous);
    for id in [3, LIMIT + 1] {
        edit(&mut pair[0].machine_mut(id));
    }
    snapshot(&pair, 0..COUNT, ORE, PLATE);
    saves(&pair, 0..COUNT);
    drop(faces);
    snapshot(&pair, 0..COUNT, ORE, PLATE);
    advance(&mut pair, &[800, 945]);
    assert!(snapshot(&pair, 0..COUNT, ORE, PLATE));
    saves(&pair, 0..COUNT);
}

#[test]
fn direct_save_keeps_absent_slots_absent_while_work_is_in_flight() {
    let mut pair = std::array::from_fn(|_| line(COUNT));
    for p in &mut pair {
        p.advance_to(17).unwrap();
        p.machine_mut(32).input = Inventory::new(10);
    }
    advance(&mut pair, &[27, 99]);
    let state = pair[1].machine_state(32);
    assert!(state.input.is_empty());
    assert_eq!(state.batches[0].progress_ms, 99);
    saves(&pair, 0..COUNT);
    snapshot(&pair, 0..COUNT, ORE, PLATE);
}

#[test]
fn sparse_ids_are_not_shifted_or_reused() {
    let mut pair = std::array::from_fn(|_| line(LIMIT));
    advance(&mut pair, &[1, 201, 317]);
    let holes = [0, 32, 67];
    for p in &mut pair {
        for id in holes {
            p.remove_machine(id).unwrap();
        }
        assert_eq!(p.add_machine(press(COUNT)), COUNT);
    }
    let ids = (0..=COUNT).filter(|id| !holes.contains(id));
    assert!(!snapshot(&pair, ids.clone(), ORE, PLATE));
    advance(&mut pair, &[419, 843]);
    snapshot(&pair, ids.clone(), ORE, PLATE);
    saves(&pair, ids);
}

#[test]
fn finishing_the_first_order_reassigns_the_last_grant_at_the_exact_boundary() {
    let mut pair = std::array::from_fn(|_| line(LIMIT));
    for p in &mut pair {
        p.machine_mut(0).set_order(recipe(), 3, 0).unwrap();
    }
    advance(&mut pair, &[0, 237, 299]);
    assert!(snapshot(&pair, 0..COUNT, ORE, PLATE));
    advance(&mut pair, &[300]);
    snapshot(&pair, 0..COUNT, ORE, PLATE);
    let completed = pair[1].machine_state(0);
    assert!(completed.batches.is_empty());
    assert_eq!(pair[1].machine_state(LIMIT).batches[0].progress_ms, 0);
    saves(&pair, 0..COUNT);
}

#[test]
fn overview_includes_the_waiting_tail_only_when_it_describes_all_stock() {
    let mut pair = std::array::from_fn(|_| {
        let mut p = Plant::new(line(LIMIT).grid().clone(), Box::new(FlowAllocator));
        for id in 0..COUNT {
            let mut m = machine(3, 1, id as u32, 10_000);
            m.set_node(1 + id % 2);
            m.input.insert(ORE, 5000);
            m.output.insert(PLATE, 9);
            m.set_order(recipe(), 30, 0).unwrap();
            p.add_machine(m);
        }
        p
    });
    advance(&mut pair, &[1, 401, 937]);
    let view = pair[1].production_overview().unwrap();
    assert_eq!(view.running, LIMIT);
    assert_eq!(view.progress_ms, 37);
    assert_eq!(view.rows.len(), COUNT);
    assert!(snapshot(&pair, 0..COUNT, ORE, PLATE));
    assert_eq!(view.rows, pair[1].production_snapshot(ORE, PLATE).as_ref());
    for row in &view.rows[LIMIT..] {
        assert_eq!((row.input, row.output, row.energy_used), (5000, 9, 0));
    }
    let face = pair[1].machine_handle(LIMIT).unwrap();
    assert!(pair[1].production_overview().is_none());
    drop(face);
    advance(&mut pair, &[1012]);
    assert!(pair[1].production_overview().is_some());
    for p in &mut pair {
        p.machine_mut(COUNT - 1).output.insert(DUST, 1);
    }
    advance(&mut pair, &[1123]);
    assert!(pair[1].production_overview().is_none());
    assert!(snapshot(&pair, 0..COUNT, ORE, PLATE));
}
