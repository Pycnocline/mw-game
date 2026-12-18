//! 每个能挖掉的实心方块拆了都要有对应物品，否则生存模式挖了没有掉落。

use mw_items::builtin;
use mw_play::VoxelGame;
use mw_stream::StreamConfig;
use mw_world::{BlockId, BlockRegistry};

/// 线缆、管线和机器分档变体由工业、物流线程的接线模块负责物品绑定，这里先不查。
const OWNED_ELSEWHERE: [&str; 14] = [
    "cable_t",
    "pipe_t",
    "fluid_pipe",
    "water_pump",
    "electrolyzer",
    "still_t",
    "fractionator",
    "cooling_rack",
    "cooler_t",
    "smelting_furnace",
    "base:tank",
    "base:panel",
    "gas_vent",
    "base:spring",
];

#[test]
fn every_breakable_block_drops_an_item() {
    let (_items, _) = builtin().unwrap();
    let game = VoxelGame::open(
        None,
        2026,
        StreamConfig {
            radius_h: 1,
            radius_v: 1,
            threads: 1,
            ..StreamConfig::default()
        },
    )
    .unwrap();
    let reg = game.registry();
    let mut missing = Vec::new();
    for raw in 1..reg.len() as u32 {
        let id = BlockId(raw);
        let Some(def) = reg.def(id) else { continue };
        if def.liquid || reg.break_ms(id) == mw_world::UNBREAKABLE {
            continue;
        }
        if OWNED_ELSEWHERE.iter().any(|x| def.name.contains(x)) {
            continue;
        }
        if game.bindings().item_of(id).is_none() {
            missing.push(def.name.clone());
        }
    }
    assert!(missing.is_empty(), "拆了没有掉落的方块：{missing:?}");
}
