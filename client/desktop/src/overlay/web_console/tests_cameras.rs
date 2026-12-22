//! 单机监控走真实的游戏线程：放下的探头出现在网页清单和地图图层里，拆掉后转为告警。

use super::tests_orders::place;
use super::*;
use mw_console_gateway::CameraProvider;
use mw_player::FrameInput;
use mw_stream::StreamConfig;
use mw_world::{BlockId, BlockPos, BlockRegistry};

#[test]
fn a_placed_camera_is_listed_and_reported_when_removed() {
    let cfg = StreamConfig {
        radius_h: 2,
        radius_v: 1,
        threads: 2,
        ..StreamConfig::default()
    };
    let mut game = VoxelGame::new(7, cfg).unwrap();
    let web = WebConsole::start(0, None).unwrap();
    for _ in 0..60 {
        game.frame(&FrameInput::default(), 1. / 60.);
    }
    let p = game.player().body.pos;
    let at = BlockPos::new(
        p.x.floor() as i32 + 2,
        p.y.floor() as i32,
        p.z.floor() as i32,
    );
    let camera = game.registry().lookup("base:camera_probe").unwrap();
    place(&mut game, at, camera);
    for _ in 0..30 {
        game.frame(&FrameInput::default(), 1. / 60.);
    }
    web.cameras.publish(&game);
    assert_eq!(web.cameras.board.cameras(ACCOUNT).len(), 1);
    assert_eq!(web.cameras.board.markers(ACCOUNT)[0]["x"], at.x);

    place(&mut game, at, BlockId(0));
    for _ in 0..30 {
        game.frame(&FrameInput::default(), 1. / 60.);
    }
    web.cameras.publish(&game);
    assert!(web.cameras.board.cameras(ACCOUNT).is_empty());
    assert_eq!(web.cameras.board.lost(ACCOUNT).len(), 1);
}
