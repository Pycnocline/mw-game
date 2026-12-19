//! A first legacy read must preserve the batch even when its order disappears.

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
        for (index, page) in data.chunks_mut(size).enumerate() {
            visit(index * size, page);
        }
    }
}

fn line() -> Plant {
    let mut grid = Grid::new(GridSpec {
        nodes: 2,
        sources: vec![source(20)],
        links: vec![Link {
            a: 0,
            b: 1,
            kind: LinkKind::Cable { rated_tier: 3 },
            capacity: 200,
        }],
        ..Default::default()
    });
    grid.set_free_output(0, 20);
    let mut line = Plant::new(grid, Box::new(FlowAllocator));
    for seq in 0..2 {
        let mut m = machine(3, 1, seq, 2_000);
        m.set_node(1);
        m.input.insert(ORE, 1_000);
        m.input.insert(STONE, 7);
        m.output.insert(PLATE, 11);
        m.output.insert(DUST, 3);
        m.set_order(stamp(), 10, 0).unwrap();
        line.add_machine(m);
    }
    line
}

// Read only the old counters first. Saving or querying batch details here
// could hide a dependency on the order later replaced by the player.
fn observed() -> Plant {
    let mut p = line();
    p.advance_parallel(1, &Pages, 1).unwrap();
    let stats = p.advance_parallel(25_500, &Pages, 1).unwrap();
    assert_eq!(stats.dense_steps, 1);
    {
        let m = p.machine(0);
        assert_eq!(m.energy_used(), 510_000);
        assert_eq!(m.input.count(ORE), 700);
        assert_eq!(m.output.count(PLATE), 211);
        assert_eq!(m.remaining_batches(), 7);
    }
    p
}

#[test]
fn cancelled_press_drops_the_third_input_once_and_no_reserved_output() {
    let mut p = observed();
    p.machine_mut(0).cancel_order();
    let active = p.remove_machine(0).unwrap();
    // Two batches finished. The third still owns 100 ore, never 100 plates.
    assert_eq!(active.output.reserved(PLATE), 100);
    assert_eq!(
        active.dismantle(),
        [(ORE, 800), (PLATE, 211), (DUST, 3), (STONE, 7)]
    );
    let waiting = p.remove_machine(1).unwrap();
    assert_eq!(waiting.status(), Status::Paused(Wait::SourceShort));
    assert_eq!(waiting.output.reserved(PLATE), 0);
    assert_eq!(
        waiting.dismantle(),
        [(ORE, 1_000), (PLATE, 11), (DUST, 3), (STONE, 7)]
    );
}

#[test]
fn cancelled_batch_can_resume_from_the_save_without_an_order() {
    let mut fast = observed();
    fast.machine_mut(0).cancel_order();
    let saved = fast.machine_state(0);
    assert!(saved.order.is_none());
    assert_eq!(saved.batches.len(), 1);
    assert_eq!(saved.batches[0].progress_ms, 5_500);

    let mut restored = line();
    restored.advance_to(25_500).unwrap();
    let mut blank = machine(3, 1, 0, 2_000);
    blank.set_node(1);
    blank.restore(saved);
    *restored.machine_mut(0) = blank;
    assert_eq!(*fast.machine(0), *restored.machine(0));
    for time in [29_999, 30_000, 30_001] {
        restored.advance_to(time).unwrap();
        fast.advance_parallel(time, &Pages, 1).unwrap();
        for id in 0..2 {
            assert_eq!(fast.machine_state(id), restored.machine(id).capture());
        }
    }
    assert_eq!(fast.machine(0).output.count(PLATE), 311);
    assert_eq!(fast.machine(0).output.reserved(PLATE), 0);
    assert_eq!(fast.machine(1).energy_used(), 20);
}

#[test]
fn new_multi_item_order_waits_for_the_original_batch_and_uses_its_own_mode() {
    let mut fast = observed();
    let mut slow = line();
    slow.advance_to(25_500).unwrap();
    let mut next = stamp();
    next.id = 22;
    next.min_tier = 2;
    next.inputs = vec![(ORE, 7), (STONE, 2)];
    next.outputs = vec![(PLATE, 1), (DUST, 4)];
    next.modes[1] = Mode {
        duration_ms: 1_200,
        power: 20,
    };
    for p in [&mut fast, &mut slow] {
        p.machine_mut(0).set_order(next.clone(), 1, 1).unwrap();
    }
    let saved = fast.machine_state(0);
    assert_eq!(saved, slow.machine(0).capture());
    let batch = &saved.batches[0];
    assert_eq!((batch.seq, batch.progress_ms), (2, 5_500));
    assert_eq!(batch.recipe_id, stamp().id);
    assert_eq!(batch.mode, stamp().modes[0]);
    assert_eq!(batch.inputs, [(ORE, 100)]);
    assert_eq!(batch.outputs, [(PLATE, 100)]);
    assert_eq!(saved.order.unwrap().recipe, next);

    for time in [29_999, 30_000, 31_199, 31_200] {
        slow.advance_to(time).unwrap();
        let stats = fast.advance_parallel(time, &Pages, 1).unwrap();
        assert_eq!(stats.fallback_solves, 1);
        assert_eq!(fast.flows(), slow.flows());
        for id in 0..2 {
            assert_eq!(fast.machine_state(id), slow.machine(id).capture());
            assert_eq!(*fast.machine(id), *slow.machine(id));
        }
        if time == 30_000 {
            let m = fast.machine(0);
            let running = &m.batches()[0];
            assert_eq!((running.seq, running.recipe_id), (3, 22));
            assert_eq!(running.duration_ms, 1_200);
            assert_eq!(m.output.count(PLATE), 311);
            assert_eq!(m.output.reserved(PLATE), 1);
            assert_eq!(m.output.reserved(DUST), 4);
        }
    }
    let done = fast.machine(0);
    assert_eq!(done.input.items(), [(ORE, 693), (STONE, 5)]);
    assert_eq!(done.output.items(), [(PLATE, 312), (DUST, 7)]);
    assert_eq!(done.energy_used(), 624_000);
    assert!(done.batches().is_empty());
    assert_eq!(fast.machine(1).batches()[0].progress_ms, 0);
}

#[test]
fn identical_active_modes_do_not_merge_distinct_recipe_definitions() {
    let mut grid = Grid::new(GridSpec {
        nodes: 2,
        sources: vec![source(80)],
        links: vec![Link {
            a: 0,
            b: 1,
            kind: LinkKind::Cable { rated_tier: 3 },
            capacity: 200,
        }],
        ..Default::default()
    });
    grid.set_free_output(0, 80);
    let mut p = Plant::new(grid, Box::new(FlowAllocator));
    let mut recipes = Vec::new();
    for i in 0..4 {
        let mut m = machine(3, 1, i, 2_000);
        m.set_node(1);
        m.input.insert(ORE, 1_000);
        let mut recipe = stamp();
        if i == 2 {
            recipe.id += 1;
        }
        if i == 3 {
            recipe.modes.push(Mode {
                duration_ms: 9,
                power: 70,
            });
        }
        m.set_order(recipe.clone(), 10, 0).unwrap();
        recipes.push(recipe);
        p.add_machine(m);
    }
    assert_eq!(p.advance_parallel(1, &Pages, 2).unwrap().star_solves, 1);
    assert_eq!(
        p.advance_parallel(18_000, &Pages, 2).unwrap().dense_steps,
        1
    );
    for (id, recipe) in recipes.iter().enumerate() {
        let saved = p.machine_state(id);
        assert_eq!(&saved.order.as_ref().unwrap().recipe, recipe);
        assert_eq!(saved.batches[0].recipe_id, recipe.id);
        assert_eq!(saved.batches[0].progress_ms, 8_000);
        assert_eq!(p.machine(id).capture(), saved);
    }
    p.machine_mut(0).cancel_order();
    assert_eq!(p.machine(1).remaining_batches(), 8);
}

#[test]
fn lowered_input_capacity_still_permits_consuming_existing_stock() {
    let [mut slow, mut fast] = [line(), line()];
    for p in [&mut slow, &mut fast] {
        p.machine_mut(0).input.set_capacity(ORE, 1);
    }
    slow.advance_to(1).unwrap();
    let stats = fast.advance_parallel(1, &Pages, 1).unwrap();
    assert_eq!(stats.star_solves, 1);
    let saved = fast.machine_state(0);
    assert_eq!(saved, slow.machine(0).capture());
    assert_eq!(fast.machine(0).input.count(ORE), 900);
    assert_eq!(*fast.machine(0), *slow.machine(0));
}
