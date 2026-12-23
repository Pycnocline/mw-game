//! 生命谐质祭坛场景进场后：核心从反应釜取生质，灌出空白符文。

use mw_play::VoxelGame;
use mw_scene::voxel::models::Models;
use mw_stream::StreamConfig;
use mw_world::BlockPos;
use mw_worldgen::FLAT_SURFACE;

#[test]
fn the_core_infuses_a_blank_rune_from_the_reactor() {
    let dir = std::env::temp_dir().join(format!("mw-trial-life-{}", std::process::id()));
    mw_trials::build("life_altar", &dir).unwrap();
    let cfg = StreamConfig {
        radius_h: 1,
        radius_v: 1,
        threads: 2,
        ..StreamConfig::default()
    };
    let mut game = VoxelGame::open_with(&Models::default(), Some(dir.clone()), 1, cfg).unwrap();
    let core = BlockPos::new(0, FLAT_SURFACE as i32 + 1, -5);
    mw_showcase::ctx::goto(&mut game, core).unwrap();
    let made = |game: &VoxelGame| {
        let page = game.site_page_at(core).expect("祭坛页");
        page.actions
            .iter()
            .any(|a| a.key.contains("rune_blank") && mw_play::parse_take(&a.key).is_some())
    };
    for _ in 0..600 {
        mw_showcase::ctx::settle(&mut game, 5);
        if made(&game) {
            break;
        }
    }
    let rows = |game: &VoxelGame| format!("{:?}", game.site_page_at(core).map(|p| p.rows));
    assert!(made(&game), "核心：{}", rows(&game));
    std::fs::remove_dir_all(&dir).unwrap();
}
