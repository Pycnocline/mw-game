//! 抽水机测试共用：找一个出生点脚下是指定流体田的种子，摆好发电机、线缆和抽水机。
#[cfg(feature = "factory")]
use mw_fluidfield::FieldMap;
use mw_play::VoxelGame;
use mw_player::FrameInput;
use mw_stream::StreamConfig;
use mw_world::BlockPos;
#[cfg(feature = "factory")]
use mw_world::BlockRegistry;
#[cfg(feature = "factory")]
use mw_worldgen::LatticeFields;

pub fn cfg() -> StreamConfig {
    StreamConfig {
        radius_h: 2,
        radius_v: 1,
        threads: 2,
        ..StreamConfig::default()
    }
}

pub fn run(game: &mut VoxelGame, frames: usize) {
    for _ in 0..frames {
        game.frame(&FrameInput::default(), 0.016);
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
}

/// 抽水机的位置：出生点旁边一格。
pub fn pump_pos(g: &VoxelGame) -> BlockPos {
    let f = g.player().body.pos;
    BlockPos::new(
        f.x.floor() as i32 + 1,
        f.y.floor() as i32 + 1,
        f.z.floor() as i32,
    )
}

/// 找一局：抽水机位置下面的田的流体满足 `want`，并且三格内不跨田。
#[cfg(feature = "factory")]
pub fn game_where(want: impl Fn(Option<&str>) -> bool) -> (VoxelGame, i64) {
    for seed in 1..400 {
        let Ok(mut g) = VoxelGame::new(seed, cfg()) else {
            continue; // 有的种子找不到出生点，按设计报错。
        };
        run(&mut g, 300);
        let p = pump_pos(&g);
        let map = LatticeFields::new(seed);
        let id = |dx: i32| {
            map.field_at(i64::from(p.x + dx), i64::from(p.z))
                .map(|f| (f.id, f.fluid))
        };
        let here = id(0);
        if (-1..=1).all(|dx| id(dx).as_ref().map(|t| t.0) == here.as_ref().map(|t| t.0))
            && want(here.as_ref().map(|t| t.1.as_str()))
        {
            return (g, seed);
        }
    }
    panic!("没有合适的种子");
}

/// 摆好发电机（脚边）、线缆和抽水机，点燃发电机，返回抽水机位置。
#[cfg(feature = "factory")]
pub fn place_pump(g: &mut VoxelGame) -> BlockPos {
    let pump_at = pump_pos(g);
    let at = |dx: i32| BlockPos::new(pump_at.x + dx, pump_at.y - 1, pump_at.z);
    let block = |g: &VoxelGame, n: &str| g.registry().lookup(n).expect(n);
    let (gen, cable, pump) = (
        block(g, "base:generator"),
        block(g, "base:cable"),
        block(g, "base:water_pump_t1"),
    );
    g.set_block(at(-1), gen);
    g.set_block(at(0), cable);
    g.set_block(at(1), cable);
    g.set_block(pump_at, pump);
    run(g, 5);
    assert!(g.industry().unwrap().add_fuel(at(-1), "coal", 20) > 0);
    pump_at
}

#[cfg(feature = "factory")]
pub fn water_in_tank(g: &mut VoxelGame, pump: BlockPos) -> u32 {
    g.industry()
        .unwrap()
        .with_machine(pump, |m| m.tanks_out[0].read().unwrap().amount())
        .unwrap()
}
