//! 外接口旁的箱子：终端看得到合计，取的时候盘里不够才动箱子。

use super::*;
use mw_items::ItemStack;

fn boxed(st: &AuthorityState) -> u32 {
    let slots = st.chests.containers.get(BOX).unwrap().slots();
    slots.iter().flatten().map(|s| s.count).sum()
}

fn shown(st: &mut AuthorityState) -> u64 {
    let (_, extra) = st
        .factory
        .as_mut()
        .unwrap()
        .vault_external(TERM, &mut st.chests.containers);
    let host = st.factory.as_mut().unwrap();
    let view = host.vault_view_with(TERM, None, &extra).unwrap();
    let line = view.lines.iter().find(|l| l.key == "plank");
    line.map_or(0, |l| l.count)
}

#[test]
fn taking_over_the_wire_drains_the_disk_then_the_box_beside_the_port() {
    let (_dir, mut st) = server();
    let plank = st.chests.containers.items().id("plank").unwrap();
    let mut slots = vec![None; 27];
    slots[0] = Some(ItemStack::new(plank, 10));
    st.chests.containers.set_slots(BOX, slots);
    assert_eq!(shown(&mut st), 18);
    let take = |qty| VaultOp::Take {
        item: "plank".into(),
        qty,
    };
    assert!(send(&mut st, 1, take(19)).is_err(), "合起来只有 18");
    assert_eq!((shown(&mut st), boxed(&st)), (18, 10));
    assert_eq!(send(&mut st, 2, take(12)).unwrap().revision, 1);
    assert_eq!((shown(&mut st), boxed(&st), bag(&st, "plank")), (6, 6, 12));
    // 全从箱子里拿时库网没有改动，修订不动。
    assert_eq!(send(&mut st, 3, take(2)).unwrap().revision, 1);
    assert_eq!((shown(&mut st), boxed(&st), bag(&st, "plank")), (4, 4, 14));
}
