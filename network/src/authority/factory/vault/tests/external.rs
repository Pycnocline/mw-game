//! 外接口旁的箱子：终端看得到合计，取的时候盘里不够才动箱子。

use super::*;
use crate::authority::hash_ticket;
use crate::authority::terrain::bulk::group;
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

#[test]
fn the_pocket_terminal_reaches_a_wireless_point_from_further_away() {
    use crate::authority::vault_reach::reaches;
    const POINT: [i32; 3] = [2, 1, 0];
    let (_dir, mut st) = server();
    // 接入点单独放，别让它进公用场景（它本身算一个终端）。
    let at = ChunkPos::new(0, 0, 0);
    st.grants.grant(hash_ticket(&[7; 32]), ME, 1, at).unwrap();
    st.wildlife.load(at);
    let block = st.block_table.id("base:vault_wireless_point").unwrap();
    st.land_bulk(&group(&[(POINT, block)])).unwrap();
    st.sync_factory().unwrap();
    let far = PlayerId(8);
    st.players.admit(far, None, [3.5, 1.0, 14.5], 0);
    assert!(!reaches(&st, far, POINT), "没拿随身终端");
    let stage = st.players.plan_give(far, "vault_tool_pocket", 1).unwrap();
    st.players.commit_stage(stage, 0);
    assert!(reaches(&st, far, POINT));
    assert!(!reaches(&st, far, TERM), "只认接入点");
    use crate::authority::vault_reach::{dock, only_by_pocket};
    assert!(only_by_pocket(&st, far, POINT));
    // 站得远不算到了跟前，不绑定也不充电。
    let host = st.factory.as_mut().unwrap();
    host.vault_spend(far.0);
    dock(&mut st, far, POINT);
    assert!(st.factory.as_ref().unwrap().vault_charged(far.0));
    assert!(st
        .factory
        .as_mut()
        .unwrap()
        .vault_view(POINT, None)
        .is_some());
}
