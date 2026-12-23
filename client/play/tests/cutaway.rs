//! 分层切开：只改画面网格，不改世界；切面以上点不中。

use glam::Vec3;
use mw_play::VoxelGame;
use mw_player::FrameInput;
use mw_stream::StreamConfig;
use mw_world::{BlockPos, BlockRegistry, AIR};

#[test]
fn cutting_hides_the_roof_from_picking_but_not_from_the_world() {
    let cfg = StreamConfig {
        radius_h: 2,
        radius_v: 2,
        threads: 2,
        ..StreamConfig::default()
    };
    let mut g = VoxelGame::open(None, 101, cfg).unwrap();
    for _ in 0..200 {
        g.frame(&FrameInput::default(), 0.016);
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    let feet = g.player().body.pos;
    let [x, y, z] = [feet.x + 4., feet.y + 8., feet.z].map(|v| v.floor() as i32);
    let dirt = g.registry().lookup("base:dirt").unwrap();
    for dy in 0..12 {
        g.set_block(BlockPos::new(x, y + dy, z), AIR);
    }
    g.set_block(BlockPos::new(x, y, z), dirt).unwrap();
    g.set_block(BlockPos::new(x, y + 6, z), dirt).unwrap();
    let eye = Vec3::new(x as f32 + 0.5, y as f32 + 10., z as f32 + 0.5);
    let down = Vec3::NEG_Y;
    assert_eq!(g.pick_far(eye, down, 32.), Some([x, y + 6, z]));

    // 屋顶先照常画出来：它可能独占一个区块，没画过就切开便无可重建。
    for _ in 0..100 {
        g.frame(&FrameInput::default(), 0.016);
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    g.set_cutaway(Some(y + 3));
    assert_eq!(g.pick_far(eye, down, 32.), Some([x, y, z]));
    assert_eq!(g.surface_below(x, z, y + 10, 20), Some(y));
    assert_eq!(g.block(BlockPos::new(x, y + 6, z)), Some(dirt), "世界没变");
    // 屋顶所在区块的画面要重建出来，不能一直停在切开前的样子。
    let roof = [x, y + 6, z].map(|v| v.div_euclid(16));
    let redrawn = (0..500).any(|_| {
        std::thread::sleep(std::time::Duration::from_millis(2));
        let out = g.frame(&FrameInput::default(), 0.016);
        out.meshes.iter().any(|m| m.key == roof.map(i64::from)) || out.removed.contains(&roof)
    });
    assert!(redrawn, "切开后屋顶区块没有重建网格");

    g.set_cutaway(None);
    assert_eq!(g.pick_far(eye, down, 32.), Some([x, y + 6, z]));
}
