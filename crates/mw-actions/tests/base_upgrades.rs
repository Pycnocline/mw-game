//! 升级槽与背部槽：装卸会改主背包和收纳包的格数，放不下就整个操作作废，账为空。
mod basekit;

use basekit::*;
use mw_actions::{Action, InvOp};

fn section(slot: u16, section: u16, button: u8) -> Action {
    Action::Inv(InvOp {
        kind: 4,
        slot,
        slot2: section,
        button,
    })
}

fn quick(slot: u16) -> Action {
    Action::Inv(InvOp {
        kind: 2,
        slot,
        slot2: 0,
        button: 0,
    })
}

fn inv_len(w: &World) -> usize {
    w.players.core(ME).unwrap().active().inv.len()
}

#[test]
fn a_strap_grows_the_main_inventory_and_taking_it_off_shrinks_it_back() {
    let mut w = World::new();
    w.join(ME, &[]);
    let base = inv_len(&w);
    w.set_cursor(ME, "strap", 1);
    let req = w.request(ME, section(0, 2, 0));
    let out = w.exec(&req).unwrap();
    assert!(out.ledger.0.is_empty());
    assert_eq!(inv_len(&w), base + 9);
    assert_eq!(w.cursor(ME), None);
    let req = w.request(ME, section(0, 2, 2));
    w.exec(&req).unwrap();
    assert_eq!(inv_len(&w), base);
    assert_eq!(w.count_in_inv(ME, "strap"), 1);
}

#[test]
fn only_matching_parts_are_accepted() {
    let mut w = World::new();
    w.join(ME, &[]);
    w.set_cursor(ME, "dirt", 3);
    let req = w.request(ME, section(0, 2, 0));
    w.exec(&req).unwrap();
    assert_eq!(w.cursor(ME), Some(("dirt".into(), 3)));
    w.set_cursor(ME, "core", 1);
    let req = w.request(ME, section(0, 2, 0));
    w.exec(&req).unwrap();
    assert_eq!(w.cursor(ME), Some(("core".into(), 1)), "核不能放进背带槽");
    let req = w.request(ME, section(3, 2, 0));
    w.exec(&req).unwrap();
    assert_eq!(w.cursor(ME), None);
}

#[test]
fn removing_a_strap_that_would_spill_items_is_refused_without_a_trace() {
    let mut w = World::new();
    w.join(ME, &[]);
    w.set_cursor(ME, "strap", 1);
    let req = w.request(ME, section(0, 2, 0));
    w.exec(&req).unwrap();
    let base = inv_len(&w) - 9;
    // 把主背包全塞满不同物品，并让多出的格里也有东西。
    let mut core = w.players.core(ME).unwrap().clone();
    for i in 0..core.active().inv.len() {
        let s = w.stack(if i % 2 == 0 { "dirt" } else { "stone" }, 64);
        core.active_mut().inv.set(i, Some(s));
    }
    w.players.insert(ME, core, 0);
    let before = w.digest();
    let req = w.request(ME, section(0, 2, 0));
    assert!(w.exec(&req).is_err(), "取下背带会让物品放不下");
    assert_eq!(inv_len(&w), base + 9, "状态原样不动");
    assert_eq!(w.digest(), before);
}

#[test]
fn shift_click_equips_a_strap_from_the_main_inventory() {
    let mut w = World::new();
    w.join(ME, &[("strap", 2)]);
    let base = inv_len(&w);
    let req = w.request(ME, quick(0));
    w.exec(&req).unwrap();
    assert_eq!(inv_len(&w), base + 9);
    assert_eq!(w.count_in_inv(ME, "strap"), 1);
}

#[test]
fn a_back_slot_pack_gives_pack_slots_and_needs_them_empty_to_come_off() {
    let mut w = World::new();
    w.join(ME, &[]);
    w.set_cursor(ME, "satchel", 1);
    let req = w.request(ME, section(0, 3, 0));
    w.exec(&req).unwrap();
    assert_eq!(w.players.core(ME).unwrap().active().pack.len(), 6);
    // 往包里放东西后卸不下来（主背包是满的）。
    let mut core = w.players.core(ME).unwrap().clone();
    let full = w.stack("dirt", 64);
    for i in 0..core.active().inv.len() {
        core.active_mut().inv.set(i, Some(full));
    }
    core.active_mut().pack.set(0, Some(w.stack("stone", 5)));
    w.players.insert(ME, core, 0);
    let before = w.digest();
    let req = w.request(ME, section(0, 3, 0));
    assert!(w.exec(&req).is_err(), "包里的东西没处放");
    assert_eq!(w.digest(), before);
}
