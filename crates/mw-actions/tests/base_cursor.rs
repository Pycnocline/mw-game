//! 光标点选箱格：与单机界面用的 `mw_items::transfer` 同一套规则，且守恒、拒绝不留痕。
mod basekit;

use basekit::terrain::CHEST;
use basekit::*;
use mw_actions::{spec, Action, ContainerOp, OpKind};
use mw_items::transfer::{click_left, click_right};
use mw_items::Cursor;

const BOX: [i32; 3] = AHEAD;

fn at(kind: u8, slot: u16, count: u32) -> Action {
    Action::Container {
        pos: BOX,
        op: ContainerOp { kind, slot, count },
    }
}

const STATES: [Option<(&str, u32)>; 7] = [
    None,
    Some(("dirt", 1)),
    Some(("dirt", 7)),
    Some(("dirt", 64)),
    Some(("cobble", 1)),
    Some(("cobble", 40)),
    Some(("cobble", 64)),
];

fn setup(cursor: Option<(&str, u32)>, slot: Option<(&str, u32)>) -> World {
    let mut w = World::new();
    w.put_block(BOX, CHEST);
    w.put_chest(BOX, &[]);
    if let Some((i, n)) = cursor {
        w.set_cursor(ME, i, n);
    }
    if let Some((i, n)) = slot {
        w.set_chest_slot(BOX, 3, i, n);
    }
    w
}

fn own(s: Option<(&str, u32)>) -> Option<(String, u32)> {
    s.map(|(i, n)| (i.to_owned(), n))
}

#[test]
fn clicks_match_the_interface_rules_for_every_combination() {
    for button in [0u8, 1] {
        for cur in STATES {
            for slot in STATES {
                let mut w = setup(cur, slot);
                // 期望值：直接用界面用的纯函数在同一对堆上算。
                let mut s = slot.map(|(i, n)| w.stack(i, n));
                let mut c = Cursor(cur.map(|(i, n)| w.stack(i, n)));
                if button == 0 {
                    click_left(&w.reg, &mut s, &mut c);
                } else {
                    click_right(&w.reg, &mut s, &mut c);
                }
                let want_slot = s.map(|s| (w.reg.get(s.item).key.clone(), s.count));
                let want_cur = c.0.map(|s| (w.reg.get(s.item).key.clone(), s.count));
                let before = w.digest();
                let req = w.request(ME, at(2 + button, 3, 0));
                match w.exec(&req) {
                    Ok(out) => {
                        assert_eq!(w.chest_slot(BOX, 3), want_slot, "{button} {cur:?} {slot:?}");
                        assert_eq!(w.cursor(ME), want_cur, "{button} {cur:?} {slot:?}");
                        assert!(out
                            .ledger
                            .check_conservation(spec(OpKind::Container).allowed)
                            .is_ok());
                    }
                    Err(_) => {
                        // 被拒绝只允许是“没有变化”，且状态不动。
                        assert_eq!(want_slot, own(slot), "{button} {cur:?} {slot:?}");
                        assert_eq!(want_cur, own(cur), "{button} {cur:?} {slot:?}");
                        assert_eq!(w.digest(), before);
                    }
                }
            }
        }
    }
}

#[test]
fn placing_a_share_from_the_cursor_checks_kind_and_room() {
    let mut w = setup(Some(("dirt", 10)), Some(("dirt", 60)));
    let ok = w.request(ME, at(4, 3, 4));
    w.exec(&ok).unwrap();
    assert_eq!(w.chest_slot(BOX, 3), Some(("dirt".into(), 64)));
    assert_eq!(w.cursor(ME), Some(("dirt".into(), 6)));
    let before = w.digest();
    for bad in [at(4, 3, 1), at(4, 3, 0), at(4, 3, 99)] {
        let req = w.request(ME, bad);
        assert!(w.exec(&req).is_err(), "{bad:?}");
    }
    assert_eq!(w.digest(), before);
    let mut w = setup(Some(("dirt", 10)), Some(("cobble", 2)));
    let req = w.request(ME, at(4, 3, 1));
    assert!(w.exec(&req).is_err(), "种类不同不能分配");
    let mut w = setup(None, None);
    let req = w.request(ME, at(4, 3, 1));
    assert!(w.exec(&req).is_err(), "光标为空");
}

#[test]
fn click_keeps_item_data_apart() {
    let mut w = setup(None, None);
    let plain = w.stack("pick_stone", 1);
    let worn = w
        .reg
        .with_entry(plain, "tool.wear", Some(5u32.to_le_bytes().to_vec()));
    let mut core = w.players.core(ME).unwrap().clone();
    core.active_mut().cursor.0 = Some(worn);
    w.players.insert(ME, core, 0);
    let req = w.request(ME, at(2, 0, 0));
    w.exec(&req).unwrap();
    let got = w.chests.get(BOX).unwrap().slots()[0].unwrap();
    assert_eq!(got, worn, "附加数据随堆一起落到箱格");
    assert_eq!(w.cursor(ME), None);
}

#[test]
fn domains_refuse_a_swap_whose_original_content_changed() {
    use mw_mod_containers::{ContainersDomain, Intent};
    use mw_runtime::action::{Domain, Reject, ResKey};
    let w = setup(None, Some(("dirt", 7)));
    let swap = |from: Option<(ResKey, u32)>| Intent::Swap {
        pos: BOX,
        slot: 3,
        from,
        to: None,
        expect: None,
    };
    let ok = ContainersDomain::check(&w.chests, &swap(Some((ResKey::plain("dirt"), 7))));
    assert!(ok.is_ok());
    let stale = ContainersDomain::check(&w.chests, &swap(Some((ResKey::plain("dirt"), 8))));
    assert_eq!(stale.unwrap_err(), Reject::Conflict);
    let over = Intent::Swap {
        pos: BOX,
        slot: 4,
        from: None,
        to: Some((ResKey::plain("dirt"), 65)),
        expect: None,
    };
    assert!(matches!(
        ContainersDomain::check(&w.chests, &over),
        Err(Reject::NoSpace { .. })
    ));
}
