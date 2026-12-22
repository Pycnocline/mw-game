//! 发电设备停着时，准星信息写明原因：风机头顶被挡和水轮旁边没有水各不相同。

#![cfg(feature = "factory")]

mod arena_kit;

use mw_play::{default_items, VoxelGame};
use mw_player::FrameInput;
use mw_stream::StreamConfig;
use mw_world::{BlockPos, BlockRegistry, AIR};

fn frames(g: &mut VoxelGame, n: usize) {
    for _ in 0..n {
        g.frame(&FrameInput::default(), 0.05);
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
}

#[test]
fn a_stopped_power_source_says_why() {
    let cfg = StreamConfig {
        radius_h: 2,
        radius_v: 2,
        threads: 2,
        ..StreamConfig::default()
    };
    let mut g = VoxelGame::open(None, 303, cfg).unwrap();
    frames(&mut g, 180);
    arena_kit::flatten(&mut g);
    let (items, _) = default_items().unwrap();
    let feet = g.player().body.pos.floor().as_ivec3();
    let at = BlockPos::new(feet.x + 3, feet.y, feet.z);
    let lid = at.offset([0, 3, 0]);
    let [hub, wheel, stone] = ["base:wind_hub", "base:waterwheel_t0", "base:stone"]
        .map(|n| g.registry().lookup(n).unwrap());
    g.set_block(lid, stone).unwrap();
    g.set_block(at, hub).unwrap();
    frames(&mut g, 40);
    let covered = g.machine_status(at, &items).unwrap();
    assert!(covered.contains("头顶"), "{covered}");
    g.set_block(at, AIR);
    g.set_block(at, wheel).unwrap();
    frames(&mut g, 40);
    let dry = g.machine_status(at, &items).unwrap();
    assert!(dry.contains("流动的水"), "{dry}");
}
