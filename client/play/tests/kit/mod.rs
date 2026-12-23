//! 本目录各集成测试共用的小工具：取景配置、推进帧数、等区块就位。
//! 每个测试只用其中几项。
#![allow(dead_code)]

use glam::Vec2;
use mw_play::{Survival, VoxelGame};
use mw_player::FrameInput;
use mw_scene::voxel::{models::Models, parts_spec::Templates};
use mw_stream::StreamConfig;
use mw_world::{BlockPos, BlockRegistry};
use std::path::Path;
use std::time::{Duration, Instant};

/// 两格水平视距、两个线程。
pub fn cfg() -> StreamConfig {
    StreamConfig {
        radius_h: 2,
        radius_v: 1,
        threads: 2,
        ..StreamConfig::default()
    }
}

/// 一格水平视距、两个线程。
pub fn cfg_near() -> StreamConfig {
    StreamConfig {
        radius_h: 1,
        radius_v: 1,
        threads: 2,
        ..StreamConfig::default()
    }
}

/// 一格水平视距、单线程。
pub fn cfg_single() -> StreamConfig {
    StreamConfig {
        radius_h: 1,
        radius_v: 1,
        threads: 1,
        ..StreamConfig::default()
    }
}

/// 空输入推进若干帧，每帧 16 毫秒。
pub fn run(game: &mut VoxelGame, frames: usize) {
    for _ in 0..frames {
        game.frame(&FrameInput::default(), 0.016);
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
}

/// 空输入推进若干帧，每帧 100 毫秒。
pub fn run_coarse(game: &mut VoxelGame, frames: usize) {
    for _ in 0..frames {
        game.frame(&FrameInput::default(), 0.1);
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
}

/// 带生存状态推进到区块就位。
pub fn settle_play(game: &mut VoxelGame, s: &mut Survival) {
    for _ in 0..300 {
        game.frame_with(&FrameInput::default(), 0.016, s);
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
}

/// 把视线压到脚下，返回瞄到的方块。
pub fn aim_down(g: &mut VoxelGame, s: &mut Survival) -> BlockPos {
    let look = FrameInput {
        mouse_delta: Vec2::new(0., 4000.),
        ..FrameInput::default()
    };
    g.frame_with(&look, 0.016, s);
    for _ in 0..400 {
        let out = g.frame_with(&FrameInput::default(), 0.016, s);
        let cell = out
            .target
            .map(|h| BlockPos::new(h.cell.x, h.cell.y, h.cell.z));
        if let Some(p) = cell.filter(|&p| g.block(p).is_some()) {
            return p;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    panic!("没有瞄准到方块");
}

/// 推进到区块就位，返回出生点斜上方的空格。
pub fn settle_above(game: &mut VoxelGame) -> BlockPos {
    for _ in 0..300 {
        game.frame(&FrameInput::default(), 0.016);
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    let f = game.player().body.pos;
    BlockPos::new(
        f.x.floor() as i32 + 2,
        f.y.floor() as i32 + 3,
        f.z.floor() as i32,
    )
}

/// 推进到玩家落地且脚下区块已载入。
pub fn settle_ground(g: &mut VoxelGame) {
    let deadline = Instant::now() + Duration::from_secs(60);
    let loaded = |g: &VoxelGame| {
        let p = g.player().body.pos;
        let cell = BlockPos::new(
            p.x.floor() as i32,
            p.y.floor() as i32 - 1,
            p.z.floor() as i32,
        );
        g.block(cell).is_some()
    };
    while Instant::now() < deadline && !(g.player().body.on_ground && !g.teleporting() && loaded(g))
    {
        g.frame(&FrameInput::default(), 1. / 60.);
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// 推进到指定格所在区块载入且流式载入空闲。
pub fn settle_loaded(game: &mut VoxelGame, p: BlockPos) {
    for _ in 0..3000 {
        game.frame(&Default::default(), 0.0);
        if game.block(p).is_some() && game.stream_is_idle() {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    panic!("区块没有载入：{p:?}");
}

/// 空输入推进两百帧。
pub fn settle_200(game: &mut VoxelGame) {
    for _ in 0..200 {
        game.frame(&FrameInput::default(), 0.016);
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
}

/// 以核心格为中心摆一辆小车。
pub fn build_car(game: &mut VoxelGame, core: BlockPos) {
    let id = |n: &str| game.registry().lookup(n).unwrap();
    let [planks, wheel, engine, middle] = [
        "base:planks",
        "base:vehicle_wheel",
        "base:vehicle_engine",
        "base:vehicle_core",
    ]
    .map(id);
    let middle = game.registry().variant(middle, 2).unwrap();
    for x in -2i32..=2 {
        for z in -2i32..=2 {
            let block = match (x.abs(), z.abs()) {
                (0, 0) => middle,
                (1, 0) => engine,
                _ => planks,
            };
            game.set_block(core.offset([x, 0, z]), block);
            if (x.abs(), z.abs()) == (2, 2) {
                game.set_block(core.offset([x, -1, z]), wheel);
            }
        }
    }
}

/// 读默认材质包的方块模型。
pub fn pack_models() -> Models {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/packs/default/");
    let read = |f: &str| std::fs::read_to_string(format!("{dir}{f}")).unwrap();
    let templates = Templates::parse(&read("models/templates.json")).unwrap();
    let blocks = read("blocks.json");
    let mut models = Models::from_pack(&templates, &blocks, &mw_play::conduit_group).unwrap();
    // 透不透明决定栅栏和玻璃板连不连，和正式客户端一样登记。
    models.add_finishes(&blocks).unwrap();
    models
}

/// 打开固定种子的存档目录。
pub fn open_seeded(dir: &Path) -> VoxelGame {
    let cfg = StreamConfig {
        radius_h: 2,
        radius_v: 1,
        threads: 2,
        ..StreamConfig::default()
    };
    VoxelGame::open(Some(dir.to_path_buf()), 2026, cfg).unwrap()
}

/// 打开固定种子的存档目录，水平视距三格。
pub fn open_wide(dir: &Path) -> VoxelGame {
    let cfg = StreamConfig {
        radius_h: 3,
        radius_v: 1,
        threads: 2,
        ..StreamConfig::default()
    };
    VoxelGame::open(Some(dir.to_path_buf()), 2026, cfg).unwrap()
}

/// 固定种子的新局。
pub fn new_game() -> VoxelGame {
    let cfg = StreamConfig {
        radius_h: 2,
        radius_v: 1,
        threads: 2,
        ..StreamConfig::default()
    };
    VoxelGame::new(7, cfg).unwrap()
}
