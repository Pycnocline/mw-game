//! Delayed and partial observation must not alter the next settlement.

mod common;
use common::*;
use mw_machine::*;
use mw_power::*;

struct Pages;

impl PageExecutor for Pages {
    fn for_each<T: Send, F: Fn(usize, &mut [T]) + Sync + Send>(
        &self,
        data: &mut [T],
        size: usize,
        f: F,
    ) {
        for (n, page) in data.chunks_mut(size).enumerate().rev() {
            f(n * size, page);
        }
    }
}

fn empty(powered: usize) -> Plant {
    let supply = powered as u64 * 20;
    let mut generator = source(supply);
    generator.port.width = 16;
    let mut grid = Grid::new(GridSpec {
        nodes: 3,
        sources: vec![generator],
        links: (1..=2)
            .map(|b| Link {
                a: 0,
                b,
                kind: LinkKind::Cable { rated_tier: 3 },
                capacity: 4000,
            })
            .collect(),
        ..Default::default()
    });
    grid.set_free_output(0, supply);
    Plant::new(grid, Box::new(FlowAllocator))
}

fn blank(id: usize) -> Machine {
    let mut m = machine(3, 1, id as u32, 10_000);
    m.set_node(1 + id % 2);
    m
}

fn recipe() -> Recipe {
    let mut r = stamp();
    r.modes[0].duration_ms = 100;
    r
}

fn press(id: usize, mixed: bool) -> Machine {
    let mut m = blank(id);
    let mut r = recipe();
    let i = id as u32;
    if mixed {
        // Same phase and power, distinct recipe, item, consumption and yield.
        r.id += i;
        r.inputs = vec![(ORE, 2 + i)];
        r.outputs = vec![(if i % 2 == 0 { PLATE } else { DUST }, 1 + i)];
    }
    m.input.insert(ORE, 50_000 - i);
    m.output.insert(r.outputs[0].0, i * 3);
    m.set_order(r, 100 + id as u64, 0).unwrap();
    m
}

fn line(count: usize, powered: usize, mixed: bool) -> Plant {
    let mut p = empty(powered);
    for id in 0..count {
        p.add_machine(press(id, mixed));
    }
    p
}

fn check(a: &Plant, b: &Plant, ids: impl IntoIterator<Item = usize>) {
    assert_eq!(a.now_ms(), b.now_ms());
    assert_eq!(a.flows(), b.flows());
    assert_eq!(a.next_machine_id(), b.next_machine_id());
    for id in ids {
        assert_eq!(
            *a.machine(id),
            *b.machine(id),
            "machine {id} at {}",
            a.now_ms()
        );
    }
}

#[test]
fn sparse_reads_between_unobserved_runs_do_not_reapply_work() {
    for (powered, mixed) in [(68, false), (51, false), (68, true), (51, true)] {
        let [mut slow, mut fast] = std::array::from_fn(|_| line(68, powered, mixed));
        slow.advance_to(1237).unwrap();
        for end in [0, 37, 100, 394, 971, 1237] {
            fast.advance_parallel(end, &Pages, 5).unwrap();
        }
        // Read both sides of the power cut, twice for one active machine.
        check(&slow, &fast, [54, 3, 50, 3]);
        slow.advance_to(3900).unwrap();
        for end in [1237, 1300, 1888, 3900] {
            let stats = fast.advance_parallel(end, &Pages, 3).unwrap();
            assert_eq!(stats.dense_steps, u64::from(!mixed && end != 1237));
        }
        check(&slow, &fast, (0..68).map(|n| (n * 11 + 5) % 68));
    }
}

#[test]
fn upgraded_face_and_direct_edits_see_the_latest_unread_batch() {
    let [mut slow, mut fast] = std::array::from_fn(|_| line(16, 16, false));
    slow.advance_to(455).unwrap();
    fast.advance_parallel(17, &Pages, 4).unwrap();
    fast.advance_parallel(455, &Pages, 4).unwrap();
    // The external handle is the first observer of this block.
    let cell = fast.machine_handle(2).unwrap().upgrade().unwrap();
    assert_eq!(*slow.machine(2), *cell.read().unwrap());
    cell.write().unwrap().cancel_order();
    slow.machine_mut(2).cancel_order();
    slow.advance_to(725).unwrap();
    fast.advance_parallel(725, &Pages, 4).unwrap();
    assert_eq!(*slow.machine(2), *cell.read().unwrap());
    assert_eq!(cell.read().unwrap().output.count(PLATE), 506);
    drop(cell);

    // Restart in phase with the other presses so all rows can advance together.
    slow.advance_to(800).unwrap();
    fast.advance_parallel(800, &Pages, 2).unwrap();
    for p in [&mut slow, &mut fast] {
        p.machine_mut(2).set_order(recipe(), 50, 0).unwrap();
    }
    slow.advance_to(1379).unwrap();
    fast.advance_parallel(836, &Pages, 2).unwrap();
    fast.advance_parallel(1379, &Pages, 2).unwrap();
    for p in [&mut slow, &mut fast] {
        let mut m = p.machine_mut(5);
        assert_eq!(m.output.extract(PLATE, 2000), 1315);
    }
    fast.advance_parallel(1400, &Pages, 3).unwrap();
    fast.advance_parallel(2011, &Pages, 3).unwrap();
    // Switch directly to the reference driver without querying intermediate state.
    fast.advance_to(2593).unwrap();
    slow.advance_to(2593).unwrap();
    check(&slow, &fast, 0..16);
}

#[test]
fn nested_readers_and_short_lived_face_share_one_current_inventory() {
    let [mut slow, mut fast] = std::array::from_fn(|_| line(16, 12, false));
    slow.advance_to(906).unwrap();
    for end in [13, 427, 906] {
        fast.advance_parallel(end, &Pages, 5).unwrap();
    }
    let edit = |m: &mut Machine| {
        assert_eq!(m.input.insert(ORE, 80), 80);
        assert_eq!(m.output.extract(PLATE, 211), 211);
    };
    edit(&mut slow.machine_mut(5));
    {
        let face = {
            let first = fast.machine(5);
            let second = fast.machine(5);
            let weak = fast.machine_handle(5).unwrap();
            assert_eq!(*first, *second);
            assert_eq!(first.output.count(PLATE), 915);
            weak
        };
        let cell = face.upgrade().unwrap();
        edit(&mut cell.write().unwrap());
    }
    // Neither a strong nor a weak handle remains to force the reference driver.
    slow.advance_to(1717).unwrap();
    fast.advance_parallel(1025, &Pages, 6).unwrap();
    fast.advance_parallel(1717, &Pages, 6).unwrap();
    check(&slow, &fast, 0..16);
    assert_eq!(fast.machine(5).input.count(ORE), 48_275);
    assert_eq!(fast.machine(5).output.count(PLATE), 1504);
}

#[test]
fn one_warm_jump_exhausts_three_orders_and_reassigns_power_at_each_boundary() {
    let [mut slow, mut fast] = std::array::from_fn(|_| line(8, 3, false));
    for p in [&mut slow, &mut fast] {
        for (id, count) in [(0, 5), (1, 8), (2, 10)] {
            p.machine_mut(id).set_order(recipe(), count, 0).unwrap();
        }
    }
    slow.advance_to(2417).unwrap();
    fast.advance_parallel(13, &Pages, 2).unwrap();
    fast.advance_parallel(327, &Pages, 2).unwrap();
    fast.advance_parallel(2417, &Pages, 2).unwrap();
    check(&slow, &fast, 0..8);
    for (id, start) in [(3, 500), (4, 800), (5, 1000)] {
        assert_eq!(fast.machine(id).energy_used(), (2417 - start) * 20);
    }
    assert_eq!(fast.machine(6).energy_used(), 0);
}

#[test]
fn reading_a_running_batch_does_not_create_an_empty_input_slot() {
    let [mut slow, mut fast] = std::array::from_fn(|_| line(1, 1, false));
    for p in [&mut slow, &mut fast] {
        p.advance_to(17).unwrap();
        p.machine_mut(0).input = Inventory::new(10);
    }
    slow.advance_to(99).unwrap();
    fast.advance_parallel(27, &Pages, 1).unwrap();
    fast.advance_parallel(99, &Pages, 1).unwrap();
    let saved = fast.machine(0).capture();
    assert_eq!(saved, slow.machine(0).capture());
    assert!(saved.input.is_empty());
    assert_eq!(saved.batches[0].progress_ms, 99);
}

#[test]
fn holes_on_page_boundaries_keep_stable_ids_and_current_inventories() {
    let [mut slow, mut fast] = std::array::from_fn(|_| line(130, 96, false));
    slow.advance_to(713).unwrap();
    fast.advance_parallel(23, &Pages, 64).unwrap();
    fast.advance_parallel(713, &Pages, 64).unwrap();
    let removed = [0, 63, 64, 129];
    for id in removed {
        let face = (id == 63).then(|| fast.machine_handle(id).unwrap());
        assert_eq!(
            slow.remove_machine(id).unwrap(),
            fast.remove_machine(id).unwrap()
        );
        if let Some(face) = face {
            assert!(face.upgrade().is_none());
        }
    }
    for p in [&mut slow, &mut fast] {
        assert_eq!(p.add_machine(press(130, false)), 130);
        assert_eq!(p.add_machine(press(131, false)), 131);
    }
    slow.advance_to(2381).unwrap();
    for t in [713, 800, 906, 2381] {
        fast.advance_parallel(t, &Pages, 64).unwrap();
    }
    check(&slow, &fast, (0..132).filter(|i| !removed.contains(i)));
    assert_eq!(fast.machine(98).energy_used(), (2381 - 713) * 20);
    assert_eq!(fast.machine(99).energy_used(), 0);
}

#[test]
fn captured_unread_machines_resume_with_different_sequences_and_phases() {
    for mixed in [true, false] {
        capture_and_resume(mixed);
    }
}

fn capture_and_resume(mixed: bool) {
    let mut seed = line(16, 16, mixed);
    let mut slow = empty(16);
    let mut fast = empty(16);
    for id in 0..16 {
        seed.advance_to(43 + id as u64 * if mixed { 137 } else { 100 })
            .unwrap();
        let mut m = blank(id);
        m.restore(seed.machine(id).capture());
        slow.add_machine(m.clone());
        fast.add_machine(m);
    }
    slow.advance_to(1557).unwrap();
    for end in [9, 57, 607, 1557] {
        fast.advance_parallel(end, &Pages, 6).unwrap();
    }

    let mut resumed = empty(16);
    resumed.advance_to(1557).unwrap();
    for id in 0..16 {
        let state = fast.machine(id).capture();
        assert_eq!(slow.machine(id).capture(), state);
        let mut m = blank(id);
        m.restore(state);
        resumed.add_machine(m);
    }
    slow.advance_to(4123).unwrap();
    resumed.advance_parallel(1720, &Pages, 7).unwrap();
    resumed.advance_parallel(4123, &Pages, 7).unwrap();
    check(&slow, &resumed, 0..16);
}
