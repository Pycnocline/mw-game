//! 用同一排产器实例重复推进，验证休眠、唤醒和复用授权的边界。
use super::super::*;
use std::sync::atomic::{AtomicUsize, Ordering};

fn indexed(f: &mut Factory, selector: &Arc<OrderSelector>, t: u64) {
    f.tick_indexed(t, &Reverse, selector, |_| {}).unwrap();
}

fn choose(_: usize, m: &Machine) -> Option<(Recipe, u64)> {
    (m.input.count(ORE) >= 100).then(|| (stamp(), 1))
}

#[test]
fn sparse_ids_player_edits_and_item_faces_wake_only_changed_rows() {
    let mut f = factory(100);
    let calls = Arc::new(AtomicUsize::new(0));
    let count = calls.clone();
    let policy: Arc<OrderSelector> = Arc::new(move |id, m| {
        count.fetch_add(1, Ordering::Relaxed);
        choose(id, m)
    });
    for i in 0..600 {
        f.plant.add_machine(machine(3, 1, i, 100));
    }
    let face = f.machine_face_range(257, 5).unwrap();
    let stale = f.machine_face_range(0, 5).unwrap();
    f.plant.remove_machine(0);
    f.plant.remove_machine(256);
    indexed(&mut f, &policy, 0);
    assert_eq!(calls.swap(0, Ordering::Relaxed), 598);
    indexed(&mut f, &policy, 100);
    assert_eq!(calls.load(Ordering::Relaxed), 0);
    let ore = mw_logistics::Stack {
        item: ORE,
        count: 200,
    };
    assert_eq!(stale.write().unwrap().give(ore), 0);
    assert_eq!(face.write().unwrap().give(ore), 200);
    f.plant.machine_mut(599).input.insert(ORE, 100);
    indexed(&mut f, &policy, 100);
    assert_eq!(calls.load(Ordering::Relaxed), 2);
    indexed(&mut f, &policy, 10_100);
    assert_eq!(f.plant.machine(257).output.count(PLATE), 100);
    assert_eq!(f.plant.machine(599).output.count(PLATE), 100);
    indexed(&mut f, &policy, 11_000);
    assert_eq!(f.plant.machine(257).input.count(ORE), 100);
    assert_eq!(face.write().unwrap().take_any(100).unwrap().count, 100);
    indexed(&mut f, &policy, 11_000);
    assert_eq!(f.plant.machine(257).input.count(ORE), 0);
    indexed(&mut f, &policy, 21_000);
    assert_eq!(f.plant.machine(257).output.count(PLATE), 100);
}

#[test]
fn policy_swap_and_retained_raw_handle_resume_after_sleep() {
    let mut f = factory(100);
    f.plant.add_machine(machine(3, 1, 0, 1000));
    let empty: Arc<OrderSelector> = Arc::new(|_, _| None);
    let policy: Arc<OrderSelector> = Arc::new(choose);
    f.plant.machine_mut(0).input.insert(ORE, 100);
    indexed(&mut f, &empty, 0);
    indexed(&mut f, &policy, 10_000);
    assert_eq!(f.plant.machine(0).output.count(PLATE), 100);
    let handle = f.plant.machine_handle(0).unwrap().upgrade().unwrap();
    indexed(&mut f, &policy, 12_000);
    handle.write().unwrap().input.insert(ORE, 100);
    indexed(&mut f, &policy, 22_000);
    assert_eq!(f.plant.machine(0).output.count(PLATE), 200);
    handle.write().unwrap().input.insert(ORE, 100);
    indexed(&mut f, &policy, 22_100);
    handle.write().unwrap().set_node(7);
    indexed(&mut f, &policy, 25_000);
    assert_eq!(f.plant.machine(0).capture().batches[0].progress_ms, 100);
}

#[test]
fn active_pages_recheck_supply_and_survive_alternating_drivers() {
    let policy: Arc<OrderSelector> = Arc::new(choose);
    let mut reference = factory(80);
    let mut live = factory(80);
    for f in [&mut live, &mut reference] {
        for i in 0..521 {
            let mut m = machine(3, 1, i, 1000);
            m.input.insert(ORE, 300);
            f.plant.add_machine(m);
        }
    }
    for (t, supply) in [
        (0, 80),
        (10, 80),
        (500, 80),
        (3000, 40),
        (3900, 0),
        (10_500, 80),
        (14_000, 80),
        (25_000, 100),
    ] {
        for f in [&mut live, &mut reference] {
            f.plant.grid_mut().set_free_output(0, supply);
        }
        reference.tick_with_orders(t, choose).unwrap();
        if t == 3900 {
            live.tick_with_orders(t, choose).unwrap();
        } else {
            indexed(&mut live, &policy, t);
        }
        assert_eq!(live.plant.flows(), reference.plant.flows());
        for id in 0..521 {
            assert_eq!(
                *live.plant.machine(id),
                *reference.plant.machine(id),
                "row {id} t={t}"
            );
        }
    }
}

#[test]
fn removing_last_machine_releases_its_grant_before_the_next_tick() {
    let mut f = factory(100);
    let mut fuel = source(100);
    fuel.kind = SourceKind::Fuel;
    let mut grid = Grid::new(GridSpec {
        nodes: 1,
        sources: vec![fuel],
        ..Default::default()
    });
    grid.add_fuel(0, 50_000);
    *f.plant.grid_mut() = grid;
    let policy: Arc<OrderSelector> = Arc::new(choose);
    let mut m = machine(3, 1, 0, 1000);
    m.input.insert(ORE, 100);
    f.plant.add_machine(m);
    indexed(&mut f, &policy, 1);
    assert_eq!(f.plant.grid().fuel(0), 49_980);
    f.plant.remove_machine(0).unwrap();
    indexed(&mut f, &policy, 100);
    assert!(f.plant.flows().loads.is_empty());
    assert_eq!(f.plant.grid().fuel(0), 49_980);
}
