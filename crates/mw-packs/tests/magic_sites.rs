//! 魔法包的站点绑定：谐质存储终端方块绑到存储站点，且模块集合能装配。
#![cfg(feature = "magic")]

use mw_runtime::WorldConfig;

#[test]
fn essence_terminal_is_bound_and_modules_build() {
    let packs = mw_packs::pack_sites();
    let found = packs
        .sites
        .iter()
        .find(|s| s.block == "base:essence_terminal")
        .expect("存储终端有绑定");
    assert_eq!(found.target, "base:essence_store");
    // 一、二级注谐台各绑一次，放置参数是档位。
    for (block, tier) in [
        ("base:infusion_table_t1", "1"),
        ("base:infusion_table_t2", "2"),
    ] {
        let t = packs
            .sites
            .iter()
            .find(|s| s.block == block)
            .expect("注谐台有绑定");
        assert_eq!((t.target, t.place_args), ("base:infusion_table", tier));
    }
    let altar = packs
        .sites
        .iter()
        .find(|s| s.block == "base:ritual_altar")
        .expect("祭台有绑定");
    assert_eq!(altar.target, "base:ritual_altar_site");
    let brew = packs
        .sites
        .iter()
        .find(|s| s.block == "base:brew_cauldron")
        .expect("熬釜有绑定");
    assert_eq!(brew.target, "base:brew_cauldron_site");
    let still = packs
        .sites
        .iter()
        .find(|s| s.block == "base:herb_distillery")
        .expect("蒸馏器有绑定");
    assert_eq!(still.target, "base:herb_distillery_site");
    // 追加在已有站点之后，不挤占前面的位置（服务端测试按下标取第一个）。
    #[cfg(feature = "culture")]
    assert_ne!(packs.sites[0].block, "base:essence_terminal");
    // 研究台不绑站点：研究是团队共享的世界级系统。
    // 研究台只绑占位站点（给站点页认坐标）；研究进度仍不绑方块。
    assert!(packs
        .sites
        .iter()
        .all(|s| s.target != "base:research_store"));
    assert!(packs.modules.build(WorldConfig::default()).is_ok());
}

#[test]
fn port_blocks_bind_to_the_same_network_with_their_kind() {
    let packs = mw_packs::pack_sites();
    for (block, kind) in mw_mod_magic::PORT_BLOCKS
        .into_iter()
        .chain(mw_mod_magic::TANK_BLOCKS)
        .chain(mw_mod_magic::PIPE_BLOCKS)
        .chain([(mw_mod_magic::BENCH_BLOCK, "bench")])
    {
        let found = packs
            .sites
            .iter()
            .find(|s| s.block == block)
            .unwrap_or_else(|| panic!("{block} 有绑定"));
        assert_eq!(found.target, "base:essence_store");
        assert_eq!(found.place_args, kind);
    }
}
