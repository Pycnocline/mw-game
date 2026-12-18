//! Item lines under the factory driver: chest to machine to chest, powered.

mod common;
use common::*;
use mw_logistics::belt::{Line, Segment};
use mw_logistics::client::{ItemLink, Shared};
use mw_logistics::grid::MotorPort;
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
