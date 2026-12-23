//! 联机的单品巨库：切换超量销毁，现状随查询回给客户端。

use super::*;
use crate::authority::terrain::bulk::group;

#[test]
fn a_player_turns_destroying_on_and_reads_the_state_back() {
    const CORE: [i32; 3] = [2, 1, 0];
    let (_dir, mut st) = server();
    let block = st.block_table.id("base:vault_bulk_core").unwrap();
    st.land_bulk(&group(&[(CORE, block)])).unwrap();
    st.sync_factory().unwrap();
    let host = st.factory.as_mut().unwrap();
    let toggle = VaultOp::Gear(GearOp::BulkVoid);
    assert!(!host.vault_apply(CORE, &toggle), "没指定物品时开不了");
    let lock = VaultOp::Gear(GearOp::BulkLock {
        item: Some("plank".into()),
    });
    assert!(host.vault_apply(CORE, &lock));
    for expected in [true, false] {
        assert!(host.vault_apply(CORE, &toggle));
        let view = host.vault_view(CORE, None).unwrap();
        let back = TerminalView::decode(&view.encode()).unwrap();
        assert_eq!(back, view, "字节往返不丢");
        let page = back.page;
        let Some(RemotePage::Bulk {
            item,
            void_overflow,
            ..
        }) = page
        else {
            panic!("{page:?}");
        };
        assert_eq!((item.as_str(), void_overflow), ("plank", expected));
    }
}
