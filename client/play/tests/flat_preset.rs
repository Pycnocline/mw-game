//! 超平坦预设：新世界按预设钉选并生成平地，存档重开后预设不变。
use mw_play::{PackConfig, VoxelGame, WorldProfile};
use mw_player::FrameInput;
use mw_scene::voxel::models::Models;
use mw_stream::StreamConfig;
use mw_world::{BlockPos, BlockRegistry};
use mw_worldgen::{FLAT_PRESET, FLAT_SURFACE};
use std::time::{Duration, Instant};

fn open(dir: &std::path::Path) -> VoxelGame {
    let cfg = StreamConfig {
        radius_h: 2,
        radius_v: 1,
        threads: 2,
        ..StreamConfig::default()
    };
    VoxelGame::open_with_preset(
        &Models::default(),
        Some(dir.to_path_buf()),
        5,
        cfg,
        WorldProfile::stable(),
        PackConfig::sandbox_only(),
        FLAT_PRESET,
    )
    .unwrap()
}

fn ground(game: &mut VoxelGame) {
    let at = BlockPos::new(3, FLAT_SURFACE as i32, 3);
    let end = Instant::now() + Duration::from_secs(60);
    while game.block(at).is_none() && Instant::now() < end {
        game.frame(&FrameInput::default(), 1. / 60.);
        std::thread::sleep(Duration::from_millis(2));
    }
}

#[test]
fn flat_world_is_pinned_flat_and_survives_reopen() {
    let dir = std::env::temp_dir().join(format!("mw-flat-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    for _ in 0..2 {
        let mut g = open(&dir);
        assert_eq!(g.generator().1, FLAT_PRESET);
        ground(&mut g);
        let grass = g.registry().lookup("base:grass").expect("草方块");
        let top = |y| g.block(BlockPos::new(3, y, 3));
        assert_eq!(top(FLAT_SURFACE as i32), Some(grass));
        assert_eq!(top(FLAT_SURFACE as i32 + 1), Some(mw_world::BlockId(0)));
        g.save().unwrap();
    }
    let _ = std::fs::remove_dir_all(&dir);
}
