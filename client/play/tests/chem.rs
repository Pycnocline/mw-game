//! 抽水机放进世界，接上发电机后自己出水，水留在出口槽里。
use mw_play::VoxelGame;
use mw_player::FrameInput;
use mw_stream::StreamConfig;
use mw_world::{BlockPos, BlockRegistry};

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
fn a_powered_water_pump_fills_its_tank() {
    let mut g = VoxelGame::new(2026, cfg()).unwrap();
    run(&mut g, 300);
    let feet = g.player().body.pos;
    let base = BlockPos::new(
        feet.x.floor() as i32 + 1,
        feet.y.floor() as i32,
        feet.z.floor() as i32,
    );
    let at = |dx: i32, dy: i32| BlockPos::new(base.x + dx, base.y + dy, base.z);
    let block = |g: &VoxelGame, n: &str| g.registry().lookup(n).expect(n);
    let (gen, cable, pump) = (
        block(&g, "base:generator"),
        block(&g, "base:cable"),
        block(&g, "base:water_pump_t1"),
    );
    g.set_block(at(0, 0), gen);
    g.set_block(at(1, 0), cable);
    g.set_block(at(2, 0), cable);
    g.set_block(at(1, 1), pump);
    run(&mut g, 5);
    assert!(g.industry().add_fuel(at(0, 0), "coal", 20) > 0);
    // 一批 2 秒出 1000 毫升；游戏时间按帧累加，给足帧数。
    run(&mut g, 600);
    let water = g
        .industry()
        .with_machine(at(1, 1), |m| m.tanks_out[0].borrow().amount())
        .unwrap();
    assert!(water >= 1_000, "抽水机应当出水，现在 {water} 毫升");
}
