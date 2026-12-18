use mw_play::VoxelGame;
use mw_player::FrameInput;
use mw_stream::StreamConfig;
use mw_world::{BlockPos, BlockRegistry, AIR};

fn cfg() -> StreamConfig {
    StreamConfig {
        radius_h: 2,
        radius_v: 1,
        threads: 2,
        ..StreamConfig::default()
    }
}

fn run(game: &mut VoxelGame, frames: usize) {
    for _ in 0..frames {
        game.frame(&FrameInput::default(), 0.016);
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
}

#[test]
fn sand_placed_in_mid_air_falls_and_lands_on_the_ground() {
    let mut g = VoxelGame::new(7, cfg()).unwrap();
    run(&mut g, 300);
    let sand = g.registry().lookup("base:sand").expect("沙已登记");
    assert!(g.registry().def(sand).unwrap().falling, "沙是重力方块");
    let f = g.player().body.pos;
    let (x, z) = (f.x.floor() as i32 + 2, f.z.floor() as i32);
    let top = f.y.floor() as i32 + 4;
    // 落点：从放置点往下数第一个非空气格的上方。
    let ground = (0..top)
        .rev()
        .map(|y| BlockPos::new(x, y, z))
        .find(|&p| g.block(p).is_some_and(|b| b != AIR))
        .expect("脚下有地面");
    let rest = BlockPos::new(x, ground.y + 1, z);
    let start = BlockPos::new(x, top, z);
    g.set_block(start, sand);
    run(&mut g, 200);
    assert_eq!(g.block(start), Some(AIR), "沙离开了原位");
    assert_eq!(g.block(rest), Some(sand), "沙落在地面上");
}

#[test]
fn digging_out_the_support_drops_the_sand_above() {
    let mut g = VoxelGame::new(7, cfg()).unwrap();
    run(&mut g, 300);
    let sand = g.registry().lookup("base:sand").unwrap();
    let f = g.player().body.pos;
    let (x, z) = (f.x.floor() as i32 + 2, f.z.floor() as i32);
    let y = f.y.floor() as i32 + 3;
    // 空中一格石头托着一块沙：先放石头，再放沙，沙不动；拿掉石头，沙落下。
    let stone = g.registry().lookup("base:stone").unwrap();
    g.set_block(BlockPos::new(x, y, z), stone);
    g.set_block(BlockPos::new(x, y + 1, z), sand);
    run(&mut g, 60);
    assert_eq!(
        g.block(BlockPos::new(x, y + 1, z)),
        Some(sand),
        "有支撑不落"
    );
    g.set_block(BlockPos::new(x, y, z), AIR);
    run(&mut g, 200);
    assert_eq!(
        g.block(BlockPos::new(x, y + 1, z)),
        Some(AIR),
        "失去支撑后落下"
    );
}
