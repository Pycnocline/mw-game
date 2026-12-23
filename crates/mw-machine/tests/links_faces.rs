//! Sided face filtering test split out of `links.rs` to stay under the line limit.
mod common;
use common::*;
use mw_logistics::belt::{Line, Segment};
use mw_logistics::client::ItemLink;
use mw_logistics::store::Chest;
use mw_logistics::Stack;
use mw_machine::*;
use std::sync::{Arc, RwLock};

#[test]
fn a_closed_face_blocks_the_line_until_it_is_opened_again() {
    let mut f = Factory::new(plant(0));
    let id = f.plant.add_machine(machine(3, 1, 0, 100));
    let _link = ItemLink {
        line: Line::new(vec![Segment::FAST]),
        pump: None,
        motor: None,
        src: Arc::new(RwLock::new(Chest::new(1, 64))),
        dst: f.machine_face(id, vec![PLATE]).unwrap(),
    };
    let face = f.sided_face(id, 1_024, Some(2)).unwrap();
    let ore = Stack {
        item: ORE,
        count: 4,
    };
    let set = |f: &mut Factory, mode| {
        f.plant.machine_mut(id).set_face_mode(2, mode);
        f.plant.sync_ports();
    };
    set(&mut f, FaceMode::Out);
    assert_eq!(face.write().unwrap().give(ore), 0, "只出的面不收货");
    set(&mut f, FaceMode::In);
    assert_eq!(face.write().unwrap().give(ore), 4);
    f.plant.machine_mut(id).output.insert(PLATE, 3);
    f.plant.sync_ports();
    assert!(
        face.write().unwrap().take(8, &|_| true).is_none(),
        "只进的面取不走"
    );
    set(&mut f, FaceMode::Both);
    assert_eq!(face.write().unwrap().take(8, &|_| true).unwrap().count, 3);
}
