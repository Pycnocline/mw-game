//! 一键搭建：按搭建清单把缺的格子铺上，结构随即成形。

#![cfg(feature = "factory")]

use mw_play::{megabuild::MegaNotice, VoxelGame};
use mw_player::FrameInput;
use mw_stream::StreamConfig;
use mw_world::{BlockPos, BlockRegistry};

fn settle(g: &mut VoxelGame, frames: u32) {
    for _ in 0..frames {
        g.frame(&FrameInput::default(), 0.016);
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
}

#[test]
fn a_multiblock_is_filled_in_over_several_frames() {
    let cfg = StreamConfig {
        radius_h: 2,
        radius_v: 2,
        threads: 2,
        ..StreamConfig::default()
    };
    let mut g = VoxelGame::open(None, 101, cfg).unwrap();
    settle(&mut g, 200);
    let feet = g.player().body.pos;
    let at = BlockPos::new(
        feet.x.floor() as i32 + 8,
        feet.y.floor() as i32 + 6,
        feet.z.floor() as i32,
    );
    let controller = g
        .registry()
        .lookup("base:incinerator_large_controller_t3")
        .unwrap();
    g.set_block(at, controller).unwrap();
    settle(&mut g, 30);
    let cells = g.megabuild_start(at);
    assert!(cells > 0);
    assert_eq!(g.megabuild_remaining(), cells);
    let done = (0..200).any(|_| g.megabuild_tick() == Some(MegaNotice::Finished));
    assert!(done, "剩 {} 格", g.megabuild_remaining());
    settle(&mut g, 30);
    assert_eq!(g.structure_plan(at), None, "结构应已成形");
}
