//! 联机的库存信号口：拿着物品点它指定种类，强度跟着库存走。

use super::*;
use crate::authority::terrain::bulk::group;

#[test]
fn a_held_item_picks_what_the_signal_port_watches() {
    const PORT: [i32; 3] = [2, 1, 0];
    let (_dir, mut st) = server();
    // 接在公用场景的线旁边。
    let block = st.block_table.id("base:vault_port_signal").unwrap();
    st.land_bulk(&group(&[(PORT, block)])).unwrap();
    st.sync_factory().unwrap();
    let host = st.factory.as_mut().unwrap();
    let pick = VaultOp::Gear(GearOp::PortItem {
        item: "plank".into(),
    });
    assert!(host.vault_apply(PORT, &pick));
    let page = host.vault_view(PORT, None).unwrap().page;
    let Some(RemotePage::Signal {
        item,
        target,
        level,
    }) = page
    else {
        panic!("{page:?}");
    };
    // 公用场景的盘里有 8 块木板。
    assert_eq!((item.as_str(), target, level), ("plank", 64, 1));
    let at = BlockPos::new(PORT[0], PORT[1], PORT[2]);
    let sent = host.vault_signals();
    assert!(sent.is_empty(), "还没走过拍子: {sent:?}");
    let chests = &mut st.chests.containers;
    host.tick_vault_ports(500, chests);
    assert_eq!(host.vault_signals(), vec![(at, Some(1))]);
}
