//! Limits of a cached interval belong to the machines that actually run.

use super::*;

fn counters(p: &mut Plant, id: usize, energy_used: u64, next_seq: u64) {
    let mut m = p.machine_mut(id);
    let mut state = m.capture();
    state.energy_used = energy_used;
    state.next_seq = next_seq;
    m.restore(state);
}

#[test]
fn denied_one_millisecond_order_does_not_force_redispatch() {
    for supply in [0, 20] {
        for size in [1, 2] {
            let mut pair = std::array::from_fn(|_| build(&[10_000, 1], supply, Case::Star));
            for p in &mut pair {
                p.machine_mut(1).set_order(recipe(1), 1, 0).unwrap();
            }
            let stats = compare(&mut pair, 4000, size);
            assert!((1..=2).contains(&stats.star_solves));
            assert_eq!(stats.skipped_ms, 0);
            assert_eq!(pair[1].machine(1).input.count(ORE), 100_000);
        }
    }
}

#[test]
fn exhausted_energy_counter_on_denied_order_does_not_stop_other_work() {
    let mut pair = std::array::from_fn(|_| build(&[1000, 1], 20, Case::Star));
    for p in &mut pair {
        counters(p, 1, u64::MAX, 0);
    }
    compare(&mut pair, 4000, 2);
    assert_eq!(pair[1].machine(0).output.count(PLATE), 400);
    assert_eq!(pair[1].machine(1).energy_used(), u64::MAX);
}

#[test]
fn exact_energy_limit_permits_endpoint_and_zero_time_solves() {
    let mut pair = std::array::from_fn(|_| build(&[1000], 20, Case::Star));
    for p in &mut pair {
        counters(p, 0, u64::MAX - 20, 0);
    }
    compare(&mut pair, 1, 1);
    compare(&mut pair, 1, 1);
    assert_eq!(pair[1].machine(0).energy_used(), u64::MAX);
    assert!(pair[1].advance_parallel(2, &Reverse, 1).is_err());
    same(&pair[0], &pair[1]);
}

#[test]
fn final_sequence_number_is_valid_but_cannot_be_reused() {
    let mut pair = std::array::from_fn(|_| build(&[1], 20, Case::Star));
    for p in &mut pair {
        p.machine_mut(0).set_order(recipe(1), 1, 0).unwrap();
        counters(p, 0, 0, u64::MAX - 1);
    }
    compare(&mut pair, 1, 1);
    assert_eq!(pair[1].machine(0).output.count(PLATE), 100);

    // At t=1, a second start would wrap the sequence counter.
    let mut p = build(&[1], 20, Case::Star);
    p.machine_mut(0).set_order(recipe(1), 2, 0).unwrap();
    counters(&mut p, 0, 0, u64::MAX - 1);
    p.advance_parallel(0, &Reverse, 1).unwrap();
    assert!(p.advance_parallel(1, &Reverse, 1).is_err());
    assert_eq!(p.machine(0).capture().next_seq, u64::MAX);
    assert_eq!(p.machine(0).input.count(ORE), 99_900);
}

#[test]
fn edits_through_a_dropped_face_invalidate_the_cached_window() {
    let mut pair = std::array::from_fn(|_| build(&[1000], 20, Case::Star));
    compare(&mut pair, 150, 1);
    for p in &mut pair {
        let face = p.machine_handle(0).unwrap();
        face.upgrade().unwrap().write().unwrap().cancel_order();
    }
    compare(&mut pair, 4000, 1);
    assert_eq!(pair[1].machine(0).output.count(PLATE), 100);
    assert_eq!(pair[1].machine(0).energy_used(), 20_000);
}

#[test]
fn held_faces_removal_and_reconnection_discard_old_grants() {
    let mut pair = std::array::from_fn(|_| build(&[500; 3], 40, Case::Star));
    compare(&mut pair, 75, 2);
    let face = pair[1].machine_handle(1).unwrap();
    assert_eq!(compare(&mut pair, 80, 2).fallback_solves, 1);
    drop(face);
    assert_eq!(compare(&mut pair, 85, 2).star_solves, 1);
    for p in &mut pair {
        let mut links = p.grid().spec().links.clone();
        links.remove(1);
        p.grid_mut().set_network(4, links);
    }
    compare(&mut pair, 1390, 3);
    let links = build(&[500; 3], 40, Case::Star).grid().spec().links.clone();
    for p in &mut pair {
        p.grid_mut().set_network(4, links.clone());
    }
    compare(&mut pair, 5100, 1);
    for p in &mut pair {
        let old = p.remove_machine(0).unwrap();
        assert_eq!(p.add_machine(old), 3);
    }
    pair[0].advance_to(6030).unwrap();
    pair[1].advance_parallel(6030, &Reverse, 2).unwrap();
    for i in 1..4 {
        assert_eq!(*pair[0].machine(i), *pair[1].machine(i));
    }
    assert_eq!(pair[0].flows(), pair[1].flows());
}

#[test]
fn cut_times_and_power_changes_match_every_intermediate_query() {
    let mut seed = 935u32;
    for _ in 0..12 {
        let mut pair = std::array::from_fn(|_| build(&[37, 71, 113, 131, 157], 100, Case::Star));
        for _ in 0..80 {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            let time = pair[0].now_ms() + u64::from(seed % 500);
            let id = (seed as usize / 17) % 5;
            for p in &mut pair {
                match seed % 9 {
                    0 => p
                        .grid_mut()
                        .set_free_output(0, u64::from((seed >> 8) % 6) * 20),
                    1 => p.machine_mut(id).cancel_order(),
                    2 => p.machine_mut(id).set_order(recipe(73), 33, 0).unwrap(),
                    3 => {
                        p.machine_mut(id).output.extract(PLATE, 200);
                    }
                    _ => (),
                }
            }
            compare(&mut pair, time, 1 + id);
        }
    }
}

#[test]
fn event_fallback_checks_counters_before_debit() {
    let mut plant = build(&[100; 2], 40, Case::Triangle);
    counters(&mut plant, 1, 0, u64::MAX);
    assert!(plant.advance_parallel(1, &Reverse, 1).is_err());
    assert_eq!(plant.now_ms(), 0);
    for id in 0..2 {
        assert_eq!(plant.machine(id).input.count(ORE), 100_000);
    }
    counters(&mut plant, 1, u64::MAX - 20, 0);
    plant.advance_parallel(1, &Reverse, 1).unwrap();
    let before = plant.machine(0).clone();
    assert!(plant.advance_parallel(2, &Reverse, 1).is_err());
    assert_eq!(plant.now_ms(), 1);
    assert_eq!(*plant.machine(0), before);
    assert_eq!(plant.machine(1).energy_used(), u64::MAX);
}

#[test]
fn custom_policy_is_used_even_when_every_load_would_fit() {
    struct ReserveAll;
    impl Allocator for ReserveAll {
        fn allocate(&self, input: &AllocInput) -> Allocation {
            FlowAllocator.allocate(&AllocInput {
                spec: input.spec,
                topo: input.topo,
                source_avail: vec![0; input.source_avail.len()],
                store_avail: input.store_avail.clone(),
                store_room: input.store_room.clone(),
                loads: input.loads,
            })
        }
    }
    for case in [Case::Star, Case::Islands] {
        let mut original = build(&[10; 3], 100, case);
        let mut custom = Plant::new(original.grid().clone(), Box::new(ReserveAll));
        for id in 0..3 {
            custom.add_machine(original.remove_machine(id).unwrap());
        }
        let stats = custom.advance_parallel(400, &Reverse, 2).unwrap();
        assert_eq!(stats.fallback_solves, 1);
        assert!(custom.flows().loads.iter().all(|r| r.granted == 0));
        assert_eq!(custom.machine(1).input.count(ORE), 100_000);
    }
}

#[test]
fn rejected_jump_preserves_unread_rows_and_allows_a_smaller_retry() {
    let mut pair = std::array::from_fn(|_| build(&[100; 3], 60, Case::Star));
    for plant in &mut pair {
        counters(plant, 2, u64::MAX - 20 * 250, 0);
    }
    let fast = &mut pair[1];
    fast.advance_parallel(1, &Reverse, 2).unwrap();
    let hot = fast.advance_parallel(211, &Reverse, 2).unwrap();
    assert_eq!(hot.dense_steps, 1);
    assert_eq!(
        fast.advance_parallel(251, &Reverse, 2),
        Err("machine energy counter exhausted")
    );
    assert_eq!(fast.now_ms(), 211);
    assert_eq!(compare(&mut pair, 250, 2).dense_steps, 1);
    assert_eq!(pair[1].machine(2).energy_used(), u64::MAX);
}

#[test]
fn editing_through_a_temporary_face_invalidates_registration_requests() {
    let mut pair = std::array::from_fn(|_| build(&[100; 3], 40, Case::Star));
    for plant in &mut pair {
        let face = plant.machine_handle(0).unwrap().upgrade().unwrap();
        face.write().unwrap().cancel_order();
    }
    compare(&mut pair, 252, 2);
    assert_eq!(pair[1].machine(0).energy_used(), 0);
    assert_eq!(pair[1].machine(2).energy_used(), 252 * 20);
}
