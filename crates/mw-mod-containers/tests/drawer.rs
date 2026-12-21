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
