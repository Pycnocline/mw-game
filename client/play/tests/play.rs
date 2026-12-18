use mw_play::VoxelGame;
use mw_player::FrameInput;
use mw_stream::StreamConfig;
use std::time::{Duration, Instant};

fn cfg() -> StreamConfig {
    StreamConfig {
        radius_h: 3,
        radius_v: 2,
        threads: 2,
        ..StreamConfig::default()
    }
}

#[test]
fn player_spawns_streams_and_settles_on_ground() {
    let mut game = VoxelGame::new(7, cfg()).unwrap();
    let start = game.player().body.pos;
    let (mut meshes, deadline) = (0, Instant::now() + Duration::from_secs(60));
    let mut grounded = false;
    while Instant::now() < deadline && !(meshes > 20 && grounded) {
        let out = game.frame(&FrameInput::default(), 1. / 60.);
        meshes += out.meshes.len();
        grounded = game.player().body.on_ground;
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(meshes > 20, "只收到 {meshes} 个网格");
    assert!(grounded, "玩家没有落到地面上");
    assert!((game.player().body.pos.y - start.y).abs() < 6.);
}
