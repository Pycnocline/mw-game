//! 世界边缘的探头：视野盒和画面字节都不丢坐标。

use mw_camera::frame::View;
use mw_camera::{Actor, ActorKind, Blocks, Facing, Frame, Volume};
use mw_coord::{coord, Coord, HORIZONTAL_LIMIT, WIDE};

#[test]
fn volumes_and_frames_keep_far_positions() {
    // 实体位置以 1/32 格计，32 位下只到约六千七百万格。
    let edge = if WIDE {
        HORIZONTAL_LIMIT - 64
    } else {
        67_000_000
    };
    let edge = Coord::try_from(edge).unwrap();
    for at in [edge, -edge] {
        for facing in (0..6).filter_map(Facing::from_code) {
            let volume = Volume::new([at, 40, -at], facing, 32);
            for i in [0, 1, 777, volume.cells() - 1] {
                assert_eq!(volume.index(volume.position(i)), Some(i));
            }
            let actor = Actor {
                pos: volume.origin.map(|v| v * coord(32) + 5),
                kind: ActorKind::Player,
            };
            let frame = Frame {
                rev: 1,
                game_ms: 2,
                truncated: false,
                view: Some(View {
                    volume,
                    blocks: Blocks::Changes(vec![(777, 3)]),
                    machines: Vec::new(),
                    cargo: Vec::new(),
                    actors: vec![actor],
                }),
            };
            assert_eq!(Frame::decode(&frame.encode()), Ok(frame));
        }
    }
}
