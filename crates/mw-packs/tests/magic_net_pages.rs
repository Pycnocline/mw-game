//! 谐质网络设备的页面登记：有页面的方块都认得出。
#![cfg(feature = "magic")]

#[test]
fn network_devices_have_pages() {
    for block in [
        mw_mod_magic::STORE_BLOCK,
        mw_mod_magic::BENCH_BLOCK,
        mw_mod_magic::PORT_BLOCKS[0].0,
        mw_mod_magic::TANK_BLOCKS[0].0,
    ] {
        assert!(mw_packs::has_site_page(block), "{block}");
    }
    assert!(!mw_packs::has_site_page(mw_mod_magic::PIPE_BLOCKS[0].0));
}
