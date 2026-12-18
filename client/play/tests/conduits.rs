use mw_logistics::conduit::{block_name, Family};
use mw_logistics::tag_look::{LookError, TagLook};
use mw_play::{LabelerAction, VoxelGame};
use mw_player::FrameInput;
use mw_stream::StreamConfig;
use mw_world::{BlockPos, BlockRegistry};
use std::time::{Duration, Instant};

/// 一局已经把玩家脚下的区块加载好，返回玩家头顶上方的一个空格。
fn game() -> (VoxelGame, BlockPos) {
    let mut g = VoxelGame::new(7, StreamConfig::default()).unwrap();
    let deadline = Instant::now() + Duration::from_secs(60);
    loop {
        g.frame(&FrameInput::default(), 1. / 60.);
        let f = g.player().body.pos;
        let p = BlockPos::new(
            f.x.floor() as i32,
            f.y.floor() as i32 + 3,
            f.z.floor() as i32,
        );
        if g.block(p).is_some() || Instant::now() > deadline {
            return (g, p);
        }
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn look(name: &str) -> TagLook {
    TagLook {
        name: name.into(),
        icon: Some(3),
        color: Some(5),
    }
}

fn conduit(game: &VoxelGame) -> mw_world::BlockId {
    game.registry()
        .lookup(&block_name(Family::ItemPipe, 0))
        .expect("管线方块已登记")
}

#[test]
fn labeling_a_conduit_stores_tag_and_look_then_removal_clears_it() {
    let (mut g, p) = game();
    let id = conduit(&g);
    g.set_block(p, id);
    assert_eq!(g.pick_tag(p), Some(0));
    let n = g.label(12, look("铁线"), &LabelerAction::Cell(p)).unwrap();
    assert_eq!(n, 1);
    assert_eq!(g.pick_tag(p), Some(12));
    assert_eq!(g.conduits().looks().name(12), "铁线");
    assert_eq!(g.conduits().looks().look(12, (0, 0)), Some((3, 5)));
    g.set_block(p, mw_world::BlockId(0));
    g.frame(&FrameInput::default(), 1. / 60.);
    assert_eq!(g.conduits().tags().tag_at(p), 0, "拆掉管线后标签清除");
}

#[test]
fn too_long_name_changes_nothing() {
    let (mut g, p) = game();
    let id = conduit(&g);
    g.set_block(p, id);
    let long = "字".repeat(25);
    assert_eq!(
        g.label(12, look(&long), &LabelerAction::Cell(p)),
        Err(LookError::NameTooLong)
    );
    assert_eq!(g.pick_tag(p), Some(0));
}

#[test]
fn non_conduit_cells_are_not_tagged() {
    let (mut g, p) = game();
    assert_eq!(g.label(3, look("x"), &LabelerAction::Cell(p)).unwrap(), 0);
}
