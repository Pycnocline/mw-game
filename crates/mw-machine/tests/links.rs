//! Item lines under the factory driver: chest to machine to chest, powered.

mod common;
use common::*;
use mw_logistics::belt::{Line, Segment};
use mw_logistics::client::{ItemLink, Shared};
use mw_logistics::grid::MotorPort;
use mw_logistics::links::{LinkSet, SharedLinks};
use mw_logistics::pump::{Drive, Pump};
use mw_logistics::store::{Chest, ItemStore};
use mw_logistics::Stack;
use mw_machine::*;
use mw_power::Port;
use std::sync::{Arc, RwLock};

fn chest(item: u32, count: u32) -> Shared<Chest> {
    let mut c = Chest::new(8, 64);
    if count > 0 {
        c.give(Stack { item, count });
    }
    Arc::new(RwLock::new(c))
}

fn motor() -> MotorPort {
    let port = Port {
        node: 0,
        tier: 3,
        width: 1,
        seq: 90,
    };
    MotorPort { port, min_tier: 0 }
}

fn recipe() -> Recipe {
    Recipe {
        id: 7,
        min_tier: 0,
        inputs: vec![(ORE, 4)],
        outputs: vec![(PLATE, 4)],
        fluids: Default::default(),
        modes: vec![Mode {
            duration_ms: 2_000,
            power: 20,
        }],
    }
}

struct Rig {
    f: Factory,
    src: Shared<Chest>,
    dst: Shared<Chest>,
    id: usize,
}

fn rig(ore: u32) -> Rig {
    let mut f = Factory::new(plant(1_000));
    let mut m = machine(3, 1, 0, 1_000);
    m.set_order(recipe(), 1_000, 0).unwrap();
    let id = f.plant.add_machine(m);
    let (src, dst) = (chest(ORE, ore), chest(ORE, 0));
    let face = |outputs: Vec<ItemId>| f.machine_face(id, outputs).unwrap();
    let feed = ItemLink {
        line: Line::new(vec![Segment::NORMAL, Segment::FAST]),
        pump: Some(Pump::new(Drive::Motor)),
        motor: Some(motor()),
        src: src.clone(),
        dst: face(vec![]),
    };
    let drain = ItemLink {
        line: Line::new(vec![Segment::FAST, Segment::NORMAL]),
        pump: None,
        motor: None,
        src: face(vec![PLATE]),
        dst: dst.clone(),
    };
    f.add_item_link(feed);
    f.add_item_link(drain);
    Rig { f, src, dst, id }
}

fn holds(r: &Rig) -> u32 {
    let m = r.f.plant.machine(r.id);
    m.input.count(ORE) + m.output.count(PLATE)
}

#[test]
fn chest_to_machine_to_chest_conserves_items_and_uses_power() {
    let mut r = rig(40);
    r.f.tick_to(120_000).unwrap();
    // Every ore became a plate in the far chest; nothing was lost on the way.
    assert_eq!(r.src.read().unwrap().total(), 0);
    assert_eq!(r.dst.read().unwrap().count_of(PLATE), 40);
    assert_eq!(holds(&r), 0);
    assert!(r.f.plant.machine(r.id).energy_used() > 0);
}

#[test]
fn slicing_time_finely_gives_the_same_factory() {
    let mut a = rig(40);
    a.f.tick_to(30_000).unwrap();
    let mut b = rig(40);
    for t in (1..=300).map(|s| s * 100) {
        b.f.tick_to(t).unwrap();
    }
    let state = |r: &Rig| {
        (
            r.src.read().unwrap().total(),
            r.dst.read().unwrap().count_of(PLATE),
            holds(r),
            r.f.plant.machine(r.id).energy_used(),
        )
    };
    assert!(state(&a).1 > 0, "something must have reached the far chest");
    assert_eq!(state(&a), state(&b));
}

#[test]
fn a_removed_machine_face_gives_and_takes_nothing() {
    let mut r = rig(40);
    r.f.tick_to(10_000).unwrap();
    let face = r.f.machine_face(r.id, vec![PLATE]).unwrap();
    r.f.plant.remove_machine(r.id);
    assert_eq!(
        face.write().unwrap().give(Stack {
            item: ORE,
            count: 4
        }),
        0
    );
    assert!(face.write().unwrap().take(4, &|_| true).is_none());
    assert!(r.f.machine_face(r.id, vec![]).is_none());
}

#[test]
fn machine_types_and_handles_are_send_and_sync() {
    fn assert_send_sync<T: Send + Sync>() {}
    assert_send_sync::<Machine>();
    assert_send_sync::<Plant>();
    assert_send_sync::<Factory>();
    assert_send_sync::<MachineFace>();
    assert_send_sync::<Cooler>();
    assert_send_sync::<FurnaceHandle>();
    assert_send_sync::<Gate>();
}

#[test]
fn item_arrival_and_departure_obey_their_own_clock() {
    let run = |steps: &[u64]| {
        let mut f = Factory::new(plant(100));
        let id = f.plant.add_machine(machine(3, 1, 0, 100));
        let face = f.machine_face(id, vec![PLATE]).unwrap();
        let out = chest(PLATE, 0);
        let links = LinkSet::new(
            vec![
                ItemLink {
                    line: Line::new(vec![Segment::FAST]),
                    pump: None,
                    motor: None,
                    src: chest(ORE, 4),
                    dst: face.clone(),
                },
                ItemLink {
                    line: Line::new(vec![Segment::NORMAL]),
                    pump: None,
                    motor: None,
                    src: face,
                    dst: out.clone(),
                },
            ],
            vec![],
        );
        let shared = Arc::new(RwLock::new(links));
        f.plant.add_client(Box::new(SharedLinks(shared.clone())));
        for &ms in steps {
            f.tick_with_orders(f.plant.now_ms() + ms, |_, m| {
                (m.input.count(ORE) >= 4).then(|| (recipe(), 1))
            })
            .unwrap();
        }
        let arrived = out.read().unwrap().count_of(PLATE);
        shared.write().unwrap().materialize();
        let line = shared.read().unwrap().items[1].line.capture();
        let machine = f.plant.machine(id).capture();
        (machine, arrived, line)
    };
    let (arrival, _, _) = run(&[500]);
    assert_eq!(arrival.batches[0].progress_ms, 0);
    assert_eq!(run(&[2_499]).0.batches[0].progress_ms, 1_999);
    let waiting = run(&[3_499]);
    assert_eq!(waiting.1, 0);
    assert_eq!(waiting, run(&[499, 1, 0, 1_999, 1, 999]));
    let done = run(&[3_500]);
    assert_eq!(done.1, 4);
    assert_eq!(done, run(&[50; 70]));
}

#[test]
fn auto_orders_fill_free_slots_without_replacing_manual_work() {
    let mut f = Factory::new(plant(100));
    let mut m = machine(3, 3, 0, 100);
    m.input.insert(ORE, 16);
    let mut manual = recipe();
    manual.id = 91;
    m.set_order(manual, 1, 0).unwrap();
    let id = f.plant.add_machine(m);
    let policy = |_: usize, m: &Machine| (m.input.count(ORE) >= 4).then(|| (recipe(), 1));
    f.tick_with_orders(0, policy).unwrap();
    let start = f.plant.machine(id).capture();
    assert_eq!(
        start
            .batches
            .iter()
            .map(|b| b.recipe_id)
            .collect::<Vec<_>>(),
        [91, 7, 7]
    );
    f.tick_with_orders(0, policy).unwrap();
    assert_eq!(start, f.plant.machine(id).capture());
    f.tick_with_orders(4_000, policy).unwrap();
    assert_eq!(f.plant.machine(id).output.count(PLATE), 16);
}

#[test]
fn catalog_face_matches_explicit_pulls_across_empty_prefix_and_reload() {
    let mut factory = Factory::new(plant(1_000));
    let mut original = machine(3, 1, 0, 100);
    original.output.insert(713, 8);
    original.output.insert(1_024, 2);
    original.output.set_capacity(300, 6);
    let slow = factory.plant.add_machine(original.clone());
    let fast = factory.plant.add_machine(original);
    let explicit = factory.machine_face(slow, (0..1_024).collect()).unwrap();
    let range = factory.machine_face_range(fast, 1_024).unwrap();
    for (step, limit) in [3, 0, 5, 2, 3, 5, 3].into_iter().enumerate() {
        if step == 4 {
            let mut reloaded = machine(3, 1, 0, 100);
            reloaded.restore(factory.plant.machine(fast).capture());
            *factory.plant.machine_mut(fast) = reloaded;
            for id in [slow, fast] {
                factory.plant.machine_mut(id).output.insert(300, 8);
                factory.plant.machine_mut(id).output.insert(1, 2);
            }
        }
        let expected = explicit.write().unwrap().take(limit, &|_| true);
        assert_eq!(range.write().unwrap().take_any(limit), expected);
        let a = factory.plant.machine(slow);
        let b = factory.plant.machine(fast);
        assert_eq!(a.capture(), b.capture());
        assert_eq!(a.output, b.output);
        assert_eq!(b.output.count(1_024), 2);
    }
}

#[test]
fn catalog_pulls_observe_filters_and_shared_priority_at_the_same_instant() {
    let mut factory = Factory::new(plant(1_000));
    let id = factory.plant.add_machine(machine(3, 1, 0, 100));
    let range = factory.machine_face_range(id, 64).unwrap();
    let custom = factory.machine_face(id, vec![41, 15]).unwrap();
    let mut line = Line::new(vec![Segment::NORMAL]);
    let mut source = range.write().unwrap();
    let mut sink = Chest::new(1, 64);
    line.advance(0, &mut *source, &mut sink);
    // 取货探过的空格子不进存档。
    assert!(factory.plant.machine(id).capture().output.is_empty());
    for item in [15, 41, 63] {
        factory.plant.machine_mut(id).output.insert(item, 1);
    }
    assert_eq!(custom.write().unwrap().take_any(1).unwrap().item, 41);
    line.whitelist = vec![63];
    line.advance(0, &mut *source, &mut sink);
    assert_eq!(line.drain(), [Stack { item: 63, count: 1 }]);
    line.whitelist.clear();
    line.advance(0, &mut *source, &mut sink);
    assert_eq!(line.drain(), [Stack { item: 15, count: 1 }]);
    assert!(source.take_any(10).is_none());
}

#[test]
fn a_closed_face_blocks_the_line_until_it_is_opened_again() {
    let mut r = rig(0);
    let id = r.id;
    let face = r.f.sided_face(id, 1_024, Some(2)).unwrap();
    let ore = Stack {
        item: ORE,
        count: 4,
    };
    let set = |f: &mut Factory, mode| f.plant.machine_mut(id).set_face_mode(2, mode);
    set(&mut r.f, FaceMode::Out);
    assert_eq!(face.write().unwrap().give(ore), 0, "只出的面不收货");
    set(&mut r.f, FaceMode::In);
    assert_eq!(face.write().unwrap().give(ore), 4);
    r.f.plant.machine_mut(id).output.insert(PLATE, 3);
    assert!(
        face.write().unwrap().take(8, &|_| true).is_none(),
        "只进的面取不走"
    );
    set(&mut r.f, FaceMode::Both);
    assert_eq!(face.write().unwrap().take(8, &|_| true).unwrap().count, 3);
}
