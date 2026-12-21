//! 终局机器（致密压缩机、星核燃料合成器）接进运转：机器登记、配方数量与能耗。
//! 期望值由分片说明与暂定平衡独立推导，不取自实现：
//! - 压缩机五档、功率 4（每 50 毫秒耗 4 份）：铁 10000 锭、100 秒，耗能 100000 / 50 × 4 = 8000；
//!   金 2000 锭、20 秒，耗能 1600；石英 5000 粉、50 秒，耗能 4000。
//!   玄武岩 5000 粉、50 秒，耗能同石英 4000；13 种致密核全部接入。
//! - 玄武岩粉是新登记的物品：压碎机（一档、功率 1）粉碎 1 块冷却玄武岩出 2 份，暂定 4 秒，
//!   耗能 4000 / 50 × 1 = 80。
//! - 合成器六档、功率 6：100 份原料 + 1 份微粒得 50 份燃料，暂定 20 秒，耗能 20000 / 50 × 6 = 2400。
#![cfg(feature = "factory")]

use mw_items::Kind;
use mw_play::VoxelGame;
use mw_stream::StreamConfig;
use mw_world::{BlockPos, BlockRegistry};

fn game() -> VoxelGame {
    let cfg = StreamConfig {
        radius_h: 2,
        radius_v: 1,
        threads: 2,
        ..StreamConfig::default()
    };
    VoxelGame::new(7, cfg).unwrap()
}

/// (输入物品键与数量, 工时, 能耗, 产物键与数量)
type Row = (Vec<(String, u32)>, u32, u32, (String, u32));

fn recipe_of(g: &VoxelGame, id: &str) -> Row {
    let r = g
        .recipes()
        .get(id)
        .unwrap_or_else(|| panic!("缺少配方 {id}"));
    let Kind::Process {
        inputs,
        time_ms,
        energy,
    } = &r.kind
    else {
        panic!("{id} 应是设备加工配方");
    };
    let key = |i| g.items().get(i).key.clone();
    (
        inputs.iter().map(|s| (key(s.item), s.count)).collect(),
        *time_ms,
        *energy,
        (key(r.output.item), r.output.count),
    )
}

#[test]
fn dense_compressor_takes_thirteen_recipes() {
    let g = game();
    let n = g
        .recipes()
        .all()
        .iter()
        .filter(|r| r.station == "dense_compressor")
        .count();
    assert_eq!(n, 13);
    let (ins, ms, energy, out) = recipe_of(&g, "shardm_endgame_dense_dense_core_iron");
    assert_eq!(ins, [("iron_ingot".to_owned(), 10_000)]);
    assert_eq!((ms, energy), (100_000, 8_000));
    assert_eq!(out, ("dense_core_iron".to_owned(), 1));
    let (ins, ms, energy, _) = recipe_of(&g, "shardm_endgame_dense_dense_core_gold");
    assert_eq!(ins, [("ingot_gold".to_owned(), 2_000)]);
    assert_eq!((ms, energy), (20_000, 1_600));
    let (ins, ms, energy, _) = recipe_of(&g, "shardm_endgame_dense_dense_core_quartz");
    assert_eq!(ins, [("powder_quartz".to_owned(), 5_000)]);
    assert_eq!((ms, energy), (50_000, 4_000));
    let (ins, ms, energy, out) = recipe_of(&g, "shardm_endgame_dense_dense_core_basalt");
    assert_eq!(ins, [("basalt_dust".to_owned(), 5_000)]);
    assert_eq!((ms, energy), (50_000, 4_000));
    assert_eq!(out, ("dense_core_basalt".to_owned(), 1));
}

#[test]
fn basalt_dust_comes_from_crushing_cooled_basalt() {
    let g = game();
    let (ins, ms, energy, out) = recipe_of(&g, "shardm_endgame_crush_basalt");
    assert_eq!(ins, [("cooled_basalt".to_owned(), 1)]);
    assert_eq!((ms, energy), (4_000, 80));
    assert_eq!(out, ("basalt_dust".to_owned(), 2));
}

#[test]
fn star_fuel_synthesizer_makes_fifty_fuel_from_feedstock_and_a_particle() {
    let g = game();
    let (ins, ms, energy, out) = recipe_of(&g, "shardm_endgame_star_fuel");
    assert_eq!(
        ins,
        [
            ("star_fuel_feedstock".to_owned(), 100),
            ("stellar_particle".to_owned(), 1)
        ]
    );
    assert_eq!((ms, energy), (20_000, 2_400));
    assert_eq!(out, ("star_core_fuel".to_owned(), 50));
}

#[test]
fn placed_endgame_machines_register_with_the_industry() {
    let mut g = game();
    for _ in 0..300 {
        g.frame(&mw_player::FrameInput::default(), 0.016);
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    let f = g.player().body.pos;
    let base = BlockPos::new(
        f.x.floor() as i32 + 2,
        f.y.floor() as i32 + 3,
        f.z.floor() as i32,
    );
    let names = ["dense_compressor", "star_fuel_synthesizer"];
    for (i, n) in names.iter().enumerate() {
        let id = g.registry().lookup(&format!("base:{n}")).unwrap();
        g.set_block(BlockPos::new(base.x, base.y, base.z + 2 * i as i32), id);
    }
    for _ in 0..5 {
        g.frame(&mw_player::FrameInput::default(), 0.016);
    }
    for (i, n) in names.iter().enumerate() {
        let at = BlockPos::new(base.x, base.y, base.z + 2 * i as i32);
        assert!(g.industry().unwrap().is_machine(at), "{n} 没有登记到工业侧");
    }
}
