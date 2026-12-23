//! 监控屏场景搭完重开后，两面屏墙都放得出画面，探头有电。

use mw_play::VoxelGame;
use mw_player::FrameInput;
use mw_scene::voxel::models::Models;
use mw_stream::StreamConfig;

#[test]
fn both_screen_walls_show_a_live_camera() {
    let dir = std::env::temp_dir().join(format!("mw-trial-monitor-{}", std::process::id()));
    mw_trials::build("monitor", &dir).unwrap();
    let cfg = StreamConfig {
        radius_h: 2,
        radius_v: 1,
        threads: 2,
        ..StreamConfig::default()
    };
    let mut game = VoxelGame::open_with(&Models::default(), Some(dir.clone()), 1, cfg).unwrap();
    for _ in 0..240 {
        game.frame(&FrameInput::default(), 1. / 60.);
    }
    let monitors = game.monitors();
    assert_eq!(monitors.len(), 12);
    assert!(monitors.iter().all(|m| m.live), "{monitors:?}");
    let mut cameras: Vec<_> = monitors
        .iter()
        .map(|m| (m.camera[0], m.camera[2]))
        .collect();
    cameras.sort_unstable();
    cameras.dedup();
    assert_eq!(cameras, [(0, -6), (8, -7)]);
    std::fs::remove_dir_all(&dir).unwrap();
}
