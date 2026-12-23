//! 长方体清单：游戏里框住的方块能导出，清单能读进蓝图。
#[allow(dead_code)]
mod common;
use common::cfg;
use mw_play::{SculptRequest, VoxelGame};
use mw_player::FrameInput;
use std::time::{Duration, Instant};

#[test]
fn a_built_selection_exports_and_the_list_loads_back() {
    let mut game = VoxelGame::new(7, cfg()).unwrap();
    let deadline = Instant::now() + Duration::from_secs(60);
    while Instant::now() < deadline && !game.player().body.on_ground {
        game.frame(&FrameInput::default(), 1. / 60.);
        std::thread::sleep(Duration::from_millis(5));
    }
    let [x, y, z] = game.player().body.pos.to_array().map(|v| v.floor() as i32);
    let (a, b) = ([x + 3, y + 10, z], [x + 5, y + 10, z]);
    game.set_sculpt_allowed(true);
    game.run_sculpt(SculptRequest::Pos1(Some(a))).unwrap();
    game.run_sculpt(SculptRequest::Pos2(Some(b))).unwrap();
    let fill = || SculptRequest::Set {
        pattern: "base:stone".into(),
    };
    // 出生点周围的区块要一会儿才装完。
    while let Err(why) = game.run_sculpt(fill()) {
        assert!(Instant::now() < deadline, "{why}");
        game.frame(&FrameInput::default(), 1. / 60.);
        std::thread::sleep(Duration::from_millis(5));
    }
    let text = game.export_boxlist(a, b).unwrap();
    assert_eq!(text, "= base:stone\n-1 0 0 1 0 0\n");
    let extra = format!("{text}= base:no_such_block\n0 1 0 0 1 0\n");
    let done = game.import_boxlist(&extra).unwrap();
    assert!(done.contains('3') && done.contains('1'), "{done}");
    assert!(game
        .import_boxlist("= base:no_such_block\n0 0 0 0 0 0")
        .is_err());
    assert!(game
        .import_boxlist("= base:stone\n0 0 0 0 0 0\n300000 0 0 300000 0 0")
        .is_err());
}
