//! 大块复制粘贴：超过一帧的量分帧放完，数量一格不差。

use mw_play::VoxelGame;
use mw_player::FrameInput;
use mw_stream::StreamConfig;
use mw_world::{BlockPos, BlockRegistry, AIR};
use std::time::{Duration, Instant};

fn settle(g: &mut VoxelGame, frames: u32) {
    for _ in 0..frames {
        g.frame(&FrameInput::default(), 0.016);
        std::thread::sleep(Duration::from_millis(2));
    }
}

#[test]
fn fifty_thousand_blocks_are_copied_and_pasted_over_frames() {
    let cfg = StreamConfig {
        radius_h: 4,
        radius_v: 3,
        threads: 2,
        ..StreamConfig::default()
    };
    let mut g = VoxelGame::open(None, 101, cfg).unwrap();
    settle(&mut g, 400);
    let feet = g.player().body.pos;
    // 在头顶的空中搭一块 50×20×50 的炸药。
    let from = BlockPos::new(
        feet.x.floor() as i32 - 25,
        feet.y.floor() as i32 + 6,
        feet.z.floor() as i32 - 25,
    );
    let charge = g.registry().lookup("base:charge").expect("炸药");
    let size = [50, 20, 50];
    for x in 0..size[0] {
        for y in 0..size[1] {
            for z in 0..size[2] {
                g.set_block(from.offset([x, y, z]), charge).unwrap();
            }
        }
    }
    let far = from.offset([size[0] - 1, size[1] - 1, size[2] - 1]);
    let t = Instant::now();
    let bp = g.blueprint_copy(from, far).expect("框得下 5 万格");
    eprintln!("复制用时 {:?}", t.elapsed());
    assert_eq!(bp.cells.iter().filter(|&&c| c > 0).count(), 50_000);

    for x in 0..size[0] {
        for y in 0..size[1] {
            for z in 0..size[2] {
                g.set_block(from.offset([x, y, z]), AIR);
            }
        }
    }
    let count = |g: &VoxelGame| {
        let mut n = 0;
        for x in 0..size[0] {
            for y in 0..size[1] {
                for z in 0..size[2] {
                    n += usize::from(g.block(from.offset([x, y, z])) == Some(charge));
                }
            }
        }
        n
    };
    settle(&mut g, 30);
    assert!(g.blueprint_paste_start(&bp, from));
    let mut frames = 0;
    let mut worst = Duration::ZERO;
    while g.pasting() {
        let t = Instant::now();
        g.frame(&FrameInput::default(), 0.016);
        worst = worst.max(t.elapsed());
        frames += 1;
        assert!(frames < 200, "放不完");
    }
    eprintln!("分 {frames} 帧放完，最慢一帧 {worst:?}");
    assert!(frames > 10);
    assert_eq!(count(&g), 50_000);
}
