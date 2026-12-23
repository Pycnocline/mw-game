//! 从游戏入口核对：铁轨还在时矿车停在轨上，轨道和垫脚都拆掉后按统一重力落到地面。

use glam::IVec3;
use mw_play::VoxelGame;
use mw_player::FrameInput;
use mw_stream::StreamConfig;
use mw_world::{BlockPos, BlockRegistry, AIR};

fn run(game: &mut VoxelGame, frames: u32) {
    for _ in 0..frames {
        game.frame(&FrameInput::default(), 0.05);
    }
}

#[test]
fn a_cart_without_its_rail_falls_to_the_ground() {
    let stream = StreamConfig {
        radius_h: 2,
        radius_v: 2,
        threads: 2,
        ..StreamConfig::default()
    };
    let mut game = VoxelGame::open(None, 303, stream).unwrap();
    for _ in 0..300 {
        game.frame(&FrameInput::default(), 0.);
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    run(&mut game, 40);
    let cell = game.player().body.pos.floor().as_ivec3() + IVec3::new(3, 8, 0);
    let at = |c: IVec3| BlockPos::new(c.x, c.y, c.z);
    let id = |g: &VoxelGame, n: &str| g.registry().lookup(n).unwrap();
    let (stone, rail) = (id(&game, "base:stone"), id(&game, "base:rail"));
    game.set_block(at(cell - IVec3::Y), stone);
    game.set_block(at(cell), rail);
    let cart = game.spawn_cart(cell, 0.0).expect("轨上能放车");
    let height = |g: &VoxelGame| g.actor_record(cart).expect("还在").pose.pos_mm[1];
    run(&mut game, 20);
    assert_eq!(height(&game), cell.y * 1_000 + 125, "有轨时不掉");
    game.set_block(at(cell), AIR);
    game.set_block(at(cell - IVec3::Y), AIR);
    run(&mut game, 10);
    let dropped = cell.y * 1_000 + 125 - height(&game);
    // 半秒自由落体约 2.5 格。
    assert!((2_000..=3_100).contains(&dropped), "掉了 {dropped}");
    run(&mut game, 60);
    let landed = height(&game);
    assert!(landed < (cell.y - 5) * 1_000, "落到地面：{landed}");
    assert_eq!(landed % 1_000, 0, "停在方块顶上：{landed}");
}
