//! 蒸汽供电场景进场后：锅炉出汽、蒸汽机发电、粉碎机持续在干活。

use mw_play::VoxelGame;
use mw_scene::voxel::models::Models;
use mw_stream::StreamConfig;
use mw_world::BlockPos;
use mw_worldgen::FLAT_SURFACE;

#[test]
fn the_boiler_keeps_the_crushers_grinding() {
    let dir = std::env::temp_dir().join(format!("mw-trial-steam-{}", std::process::id()));
    mw_trials::build("steam", &dir).unwrap();
    let cfg = StreamConfig {
        radius_h: 1,
        radius_v: 1,
        threads: 2,
        ..StreamConfig::default()
    };
    let mut game = VoxelGame::open_with(&Models::default(), Some(dir.clone()), 1, cfg).unwrap();
    let mill = BlockPos::new(0, FLAT_SURFACE as i32 + 1, -8);
    mw_showcase::ctx::goto(&mut game, mill).unwrap();
    mw_showcase::ctx::settle(&mut game, 30);
    let (items, _) = mw_play::default_items().unwrap();
    assert_eq!(game.machine_status(mill, &items).as_deref(), Some("运行中"));
    mw_showcase::ctx::advance_ms(&mut game, 30_000);
    assert_eq!(game.machine_status(mill, &items).as_deref(), Some("运行中"));
    std::fs::remove_dir_all(&dir).unwrap();
}
