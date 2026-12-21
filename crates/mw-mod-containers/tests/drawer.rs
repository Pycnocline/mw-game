//! 抽屉柜：容器带每格容量覆盖值，域按它核对放入，提交后与编码都保留它。

mod common;

use common::*;
use mw_mod_containers::{Chest, Containers, Dir, Intent};
use mw_runtime::action::Reject;

fn put(count: u32) -> Intent {
    Intent::Transfer {
        pos: POS,
        slot: 0,
        count,
        dir: Dir::FromPlayer,
        key: plain("stone"),
        expect: None,
    }
}

/// 单格抽屉柜：1 格，每格容量 2048（stone 的堆叠上限是 64）。
fn drawer() -> Containers {
    let mut c = Containers::new(items());
    c.insert(POS, Chest::new(1, items()).with_slot_cap(Some(2048)));
    c
}

#[test]
fn a_slot_takes_up_to_its_own_capacity_not_the_stack_limit() {
    let mut c = drawer();
    run(&mut c, &put(2000)).unwrap();
    assert_eq!(slot(&c, 0), Some((plain("stone"), 2000)));
    // 再放 48 刚好满，再多 1 个就不行，整份拒绝。
    run(&mut c, &put(48)).unwrap();
    assert!(matches!(run(&mut c, &put(1)), Err(Reject::NoSpace { .. })));
    assert_eq!(slot(&c, 0), Some((plain("stone"), 2048)));
}

#[test]
fn the_capacity_survives_commits_and_the_byte_encoding() {
    let mut c = drawer();
    run(&mut c, &put(100)).unwrap();
    assert_eq!(c.get(POS).unwrap().slot_cap(), Some(2048), "提交后保留");
    let back = Containers::decode(&c.encode().unwrap(), items()).unwrap();
    assert_eq!(back.get(POS).unwrap().slot_cap(), Some(2048), "编码后保留");
    assert_eq!(back.get(POS).unwrap().total(), 100);
    // 宿主整体换槽位（工厂线同步）也不丢容量。
    let mut c = back;
    let mut slots = c.get(POS).unwrap().slots().to_vec();
    slots[0] = None;
    c.set_slots(POS, slots);
    assert_eq!(c.get(POS).unwrap().slot_cap(), Some(2048));
}

/// 双格抽屉柜：2 格，每格 1024。第 0 格已放 stone。
fn two_slot_drawer() -> Containers {
    let mut c = Containers::new(items());
    c.insert(POS, Chest::new(2, items()).with_slot_cap(Some(1024)));
    run(&mut c, &put(10)).unwrap();
    c
}

#[test]
fn one_kind_never_takes_a_second_slot() {
    let mut c = two_slot_drawer();
    // 手动把同种物品放进空的第 1 格：拒绝，柜子不变。
    let second = Intent::Transfer {
        pos: POS,
        slot: 1,
        count: 5,
        dir: Dir::FromPlayer,
        key: plain("stone"),
        expect: None,
    };
    assert!(matches!(run(&mut c, &second), Err(Reject::Invalid(_))));
    assert_eq!(slot(&c, 1), None);
    // 另一种物品可以占第 1 格。
    let other = Intent::Transfer {
        pos: POS,
        slot: 1,
        count: 5,
        dir: Dir::FromPlayer,
        key: plain("gear"),
        expect: None,
    };
    run(&mut c, &other).unwrap();
    assert_eq!(slot(&c, 1), Some((plain("gear"), 5)));
}

#[test]
fn giving_more_than_a_slot_holds_does_not_open_another_slot() {
    use mw_items::ItemId;
    let mut chest = Chest::new(2, items()).with_slot_cap(Some(1024));
    let stone = mw_mod_containers::ChestStack::new(ItemId(0), 1500);
    // 手算：空柜先开一格放 1024，余下 476 不再开第二格。
    assert_eq!(chest.give(stone), 1024);
    assert_eq!(chest.slots()[1], None);
    // 普通箱子照旧可以占多格。
    let mut plain_chest = Chest::new(2, items());
    assert_eq!(plain_chest.give(stone), 128);
}
