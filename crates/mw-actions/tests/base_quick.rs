//! 整格移进箱子：扣的正是被点的背包格，箱子先补同种堆再填空格，放不下的留在原格。
mod basekit;

use basekit::terrain::CHEST;
use basekit::*;
use mw_actions::{spec, Action, ContainerOp, OpKind};

const BOX: [i32; 3] = AHEAD;

fn quick(slot: u16, count: u32) -> Action {
    Action::Container {
        pos: BOX,
        op: ContainerOp {
            kind: 5,
            slot,
            count,
        },
    }
}

fn setup(chest: &[(&str, u32)], held: &[(&str, u32)]) -> World {
    let mut w = World::new();
    w.put_block(BOX, CHEST);
    w.put_chest(BOX, chest);
    w.join(ME, held);
    w
}

fn slot_of(w: &World, i: usize) -> Option<(String, u32)> {
    let s = w.players.core(ME).unwrap().active().inv.get(i)?;
    Some((w.reg.get(s.item).key.clone(), s.count))
}

#[test]
fn the_clicked_slot_is_emptied_into_the_chest_and_stays_conserved() {
    let mut w = setup(&[("dirt", 60)], &[("cobble", 5), ("dirt", 10), ("dirt", 3)]);
    let req = w.request(ME, quick(1, 10));
    let out = w.exec(&req).unwrap();
    assert_eq!(slot_of(&w, 1), None, "被点的格清空");
    assert_eq!(slot_of(&w, 2), Some(("dirt".into(), 3)), "别的格不动");
    assert_eq!(
        w.chest_slot(BOX, 0),
        Some(("dirt".into(), 64)),
        "先补满同种堆"
    );
    assert_eq!(
        w.chest_slot(BOX, 1),
        Some(("dirt".into(), 6)),
        "余下的进空格"
    );
    assert!(out
        .ledger
        .check_conservation(spec(OpKind::Container).allowed)
        .is_ok());
    assert_eq!(w.total("dirt"), 73);
}

#[test]
fn what_does_not_fit_stays_in_the_slot_and_a_full_chest_refuses() {
    let mut w = setup(&[], &[("dirt", 40)]);
    for i in 0..27 {
        w.set_chest_slot(BOX, i, "cobble", 64);
    }
    w.set_chest_slot(BOX, 4, "dirt", 60);
    let req = w.request(ME, quick(0, 40));
    w.exec(&req).unwrap();
    assert_eq!(w.chest_slot(BOX, 4), Some(("dirt".into(), 64)));
    assert_eq!(slot_of(&w, 0), Some(("dirt".into(), 36)));
    w.set_chest_slot(BOX, 4, "dirt", 64);
    let before = w.digest();
    let req = w.request(ME, quick(0, 36));
    assert!(w.exec(&req).is_err(), "箱子满了");
    assert_eq!(w.digest(), before);
}

#[test]
fn an_empty_or_missing_slot_is_refused_without_a_trace() {
    let mut w = setup(&[], &[("dirt", 4)]);
    let before = w.digest();
    for bad in [quick(7, 1), quick(900, 1)] {
        let req = w.request(ME, bad);
        assert!(w.exec(&req).is_err());
    }
    assert_eq!(w.digest(), before);
}
