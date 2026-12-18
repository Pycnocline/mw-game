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

/// 脚边一处空地：返回（放水源的位置，它正下方的地面格）。
fn spot(g: &VoxelGame) -> (BlockPos, BlockPos) {
    let f = g.player().body.pos;
    let (x, z) = (f.x.floor() as i32 + 2, f.z.floor() as i32);
    let top = f.y.floor() as i32 + 5;
    let ground = (0..top)
        .rev()
        .map(|y| BlockPos::new(x, y, z))
        .find(|&p| g.block(p).is_some_and(|b| b != AIR))
        .expect("脚下有地面");
    (BlockPos::new(x, ground.y + 3, z), ground)
}

#[test]
fn a_water_source_flows_down_and_spreads_then_drains_when_removed() {
    let mut g = VoxelGame::new(7, cfg()).unwrap();
    run(&mut g, 300);
    let water = g.registry().lookup("base:water").expect("水已登记");
    let (src, ground) = spot(&g);
    g.set_block(src, water);
    run(&mut g, 250);
    let is_water =
        |g: &VoxelGame, p: BlockPos| g.block(p).is_some_and(|b| g.registry().fluid(b).is_some());
    let above_ground = BlockPos::new(ground.x, ground.y + 1, ground.z);
    assert!(is_water(&g, src.offset([0, -1, 0])), "水往下流");
    assert!(is_water(&g, above_ground), "流到地面");
    assert!(
        is_water(&g, above_ground.offset([1, 0, 0]))
            || is_water(&g, above_ground.offset([-1, 0, 0])),
        "落地后向四周铺开"
    );
    g.set_block(src, AIR);
    run(&mut g, 400);
    assert!(
        !is_water(&g, src.offset([0, -1, 0])),
        "水源移走后流动部分退去"
    );
    assert!(!is_water(&g, above_ground), "地面上的水也退去");
}

#[test]
fn digging_next_to_the_sea_lets_water_in() {
    let mut g = VoxelGame::new(7, cfg()).unwrap();
    run(&mut g, 300);
    let water = g.registry().lookup("base:water").unwrap();
    let (src, ground) = spot(&g);
    // 地面上挖出一个深坑，旁边放一个水源，水会流进坑里。
    let pit = ground;
    g.set_block(pit, AIR);
    g.set_block(BlockPos::new(pit.x + 1, pit.y + 1, pit.z), water);
    let _ = src;
    run(&mut g, 250);
    assert!(
        g.block(pit)
            .is_some_and(|b| g.registry().fluid(b).is_some()),
        "水流进挖开的坑"
    );
}
