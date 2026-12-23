//! 仪式祭台场景进场后：认得出摆好的法阵，储量在涨。

use mw_play::VoxelGame;
use mw_scene::voxel::models::Models;
use mw_stream::StreamConfig;
use mw_world::BlockPos;
use mw_worldgen::FLAT_SURFACE;

#[test]
fn the_altar_sees_its_circle_and_charges() {
    let dir = std::env::temp_dir().join(format!("mw-trial-ritual-{}", std::process::id()));
    mw_trials::build("ritual", &dir).unwrap();
    let cfg = StreamConfig {
        radius_h: 1,
        radius_v: 1,
        threads: 2,
        ..StreamConfig::default()
    };
    let mut game = VoxelGame::open_with(&Models::default(), Some(dir.clone()), 1, cfg).unwrap();
    let altar = BlockPos::new(0, FLAT_SURFACE as i32 + 1, -10);
    mw_showcase::ctx::goto(&mut game, altar).unwrap();
    mw_showcase::ctx::settle(&mut game, 200);
    let page = game.site_page_at(altar).expect("祭台页");
    let row = |key: &str| {
        let value = page
            .rows
            .iter()
            .find(|r| r.0 == key)
            .map(|r| format!("{:?}", r.1));
        value.expect(key)
    };
    assert!(
        row("altar_circle").contains("\"7\""),
        "{}",
        row("altar_circle")
    );
    assert!(
        !row("altar_charge").contains("\"0 / 0\""),
        "{}",
        row("altar_charge")
    );
    std::fs::remove_dir_all(&dir).unwrap();
}
