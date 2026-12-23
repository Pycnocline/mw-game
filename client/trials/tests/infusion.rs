//! 自动注谐场景进场后：机械臂取料、摆料、启动，注谐台做出共振晶。

use mw_play::VoxelGame;
use mw_scene::voxel::models::Models;
use mw_stream::StreamConfig;
use mw_world::BlockPos;
use mw_worldgen::FLAT_SURFACE;

#[test]
fn the_arm_makes_a_resonance_crystal_unattended() {
    let dir = std::env::temp_dir().join(format!("mw-trial-infusion-{}", std::process::id()));
    mw_trials::build("infusion", &dir).unwrap();
    let cfg = StreamConfig {
        radius_h: 1,
        radius_v: 1,
        threads: 2,
        ..StreamConfig::default()
    };
    let mut game = VoxelGame::open_with(&Models::default(), Some(dir.clone()), 1, cfg).unwrap();
    let table = BlockPos::new(0, FLAT_SURFACE as i32 + 1, -6);
    let arm = BlockPos::new(1, table.y, table.z);
    mw_showcase::ctx::goto(&mut game, table).unwrap();
    let made = |game: &VoxelGame| {
        let page = game.site_page_at(table).expect("注谐台页");
        page.actions
            .iter()
            .any(|a| a.key.contains("resonance_crystal") && mw_play::parse_take(&a.key).is_some())
    };
    for _ in 0..600 {
        mw_showcase::ctx::settle(&mut game, 5);
        if made(&game) {
            break;
        }
    }
    let rows = |game: &VoxelGame, at| format!("{:?}", game.site_page_at(at).map(|p| p.rows));
    assert!(
        made(&game),
        "台：{} 臂：{}",
        rows(&game, table),
        rows(&game, arm)
    );
    std::fs::remove_dir_all(&dir).unwrap();
}
