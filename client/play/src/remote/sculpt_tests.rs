//! 联机选区权杖：点两下记角并告诉服务端，不挖不放。

use super::tests::remote;
use crate::{RemoteSculpt, SculptRequest};
use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos};

#[test]
fn the_wand_marks_corners_and_tells_the_server() {
    let mut game = remote();
    game.apply_remote_chunk(ChunkPos::new(0, 0, 0), Chunk::default());
    let on = game.remote_sculpt(SculptRequest::Wand(Some(true)));
    assert!(matches!(on, RemoteSculpt::Local(Ok(_))));
    let sent = game.remote_sculpt(SculptRequest::Pos1(Some([1, 2, 3])));
    assert_eq!(sent, RemoteSculpt::Send(Some("//pos1 1 2 3".to_owned())));
    assert_eq!(game.sculpt_outline(), Some(([1, 2, 3], [1, 2, 3])));
    assert_eq!(
        game.remote_sculpt(SculptRequest::Copy),
        RemoteSculpt::Send(None)
    );
    assert_eq!(
        game.remote_sculpt(SculptRequest::Sel),
        RemoteSculpt::Send(None)
    );
    assert_eq!(game.sculpt_outline(), None);

    let stone = game.registry.lookup("base:stone").unwrap();
    let mut chunk = Chunk::default();
    chunk.set(BlockPos::new(2, 2, 2).local(), stone);
    game.apply_remote_chunk(ChunkPos::new(0, 0, 0), chunk);
    let input = mw_player::FrameInput {
        attack_held: true,
        use_pressed: true,
        ..Default::default()
    };
    let view = mw_player::WorldView::new(game.dim.streamer.world(), &*game.registry);
    let mut out = game.player.update(&view, &input, 0.0);
    out.target = Some(mw_player::Hit {
        cell: glam::IVec3::new(2, 2, 2),
        normal: glam::IVec3::Y,
        distance: 2.0,
    });
    assert!(game.step_sculpt_tool(&input, &mut out, &mut Vec::new()));
    assert_eq!(game.take_remote_lines(), ["//pos1 2 2 2", "//pos2 2 2 2"]);
}
