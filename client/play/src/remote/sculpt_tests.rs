//! 联机选区权杖：点两下记角并告诉服务端，不挖不放。

use super::tests::remote;
use crate::{RemoteSculpt, SculptBrushRequest, SculptRequest};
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

#[test]
fn a_bound_brush_sends_where_it_was_clicked() {
    let mut game = remote();
    game.apply_remote_chunk(ChunkPos::new(0, 0, 0), Chunk::default());
    let brush = SculptBrushRequest::Sphere {
        pattern: "stone".into(),
        radius: 2,
    };
    let bound = game.remote_sculpt(SculptRequest::Brush(brush));
    assert!(matches!(bound, RemoteSculpt::Local(Ok(_))), "{bound:?}");
    let input = mw_player::FrameInput {
        use_pressed: true,
        ..Default::default()
    };
    let view = mw_player::WorldView::new(game.dim.streamer.world(), &*game.registry);
    let mut out = game.player.update(&view, &input, 0.0);
    // 在视线前方三格放一块石头让它点中。
    let p = out.camera.eye + game.player.look.direction().as_dvec3() * 3.0;
    let at = BlockPos::new(p.x.floor() as i32, p.y.floor() as i32, p.z.floor() as i32);
    let stone = game.registry.lookup("base:stone").unwrap();
    let mut chunk = Chunk::default();
    chunk.set(at.local(), stone);
    game.apply_remote_chunk(at.chunk(), chunk);
    assert!(game.step_sculpt_tool(&input, &mut out, &mut Vec::new()));
    let line = format!("//brushat {} {} {} sphere stone 2", at.x, at.y, at.z);
    assert_eq!(game.take_remote_lines(), [line]);
    game.remote_sculpt(SculptRequest::Brush(SculptBrushRequest::Off));
    assert!(!game.step_sculpt_tool(&input, &mut out, &mut Vec::new()));
    assert!(game.take_remote_lines().is_empty());
}
