//! 有窗口的方块在真实装配出来的方块表里都能右键使用，否则单机打不开它们。

use mw_play::VoxelGame;
use mw_stream::StreamConfig;
use mw_world::BlockRegistry;

#[test]
fn every_block_with_a_window_can_be_right_clicked() {
    let cfg = StreamConfig {
        radius_h: 1,
        radius_v: 1,
        threads: 1,
        ..StreamConfig::default()
    };
    let game = VoxelGame::new(7, cfg).unwrap();
    let reg = game.registry();
    let machines = mw_content::shell_window_blocks().unwrap();
    let closed: Vec<&str> = (0..reg.len())
        .filter_map(|i| reg.def(mw_world::BlockId(i as u32)))
        .filter(|d| !d.usable)
        .filter(|d| mw_packs::has_site_page(&d.name) || machines.contains(&d.name))
        .map(|d| d.name.as_str())
        .collect();
    assert!(closed.is_empty(), "打不开窗口：{closed:?}");
    // 抽查：终局控制器、料口、批量钻机和普通分片机器都在内。
    for name in [
        "catalyst_forge_controller",
        "catalyst_forge_item_in",
        "resolver_sample_port",
        "bulk_drill_t1",
        "centrifuge_t1",
    ] {
        let id = reg.lookup(&format!("base:{name}")).unwrap();
        assert!(reg.is_usable(id), "{name}");
    }
}
