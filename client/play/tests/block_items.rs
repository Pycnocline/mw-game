//! 每个能挖掉的实心方块拆了都要有对应物品，否则生存模式挖了没有掉落。

use mw_play::default_items;
use mw_play::VoxelGame;
use mw_stream::StreamConfig;
use mw_world::{BlockId, BlockRegistry};

/// 地貌装饰由世界线程负责物品绑定，这里先不查。
const OWNED_ELSEWHERE: [&str; 3] = ["base:panel", "gas_vent", "base:spring"];

/// 整板外观方块只给网格当贴图用，从不出现在世界里（见 mw-content 的 `PLATE_BLOCK`、`PLATE_BRICK_BLOCK`），没有物品。
const APPEARANCE_ONLY: [&str; 2] = ["base:plate_casing", "base:plate_brick"];

/// 天气铺出来的方块拆掉不给东西，否则下雪等于白送雪块。
const NO_DROP: [&str; 1] = ["base:snow_layer"];

/// 农耕玩法包的耕地与作物阶段通过 `FarmPack::on_break_block` 动态结算掉落。
#[cfg(feature = "farm")]
const FARM_DYNAMIC_DROPS: [&str; 5] = [
    "base:farmland",
    "base:crop_wheat_s1",
    "base:crop_wheat_s2",
    "base:crop_wheat_s3",
    "base:crop_wheat_s4",
];

/// 区域与遗迹物品表随 `mw-content`（`factory` 特性）装入；纯沙盒不拉取该扩展包。
#[cfg(not(feature = "factory"))]
const REGION_OWNED: &[&str] = &[
    "base:ruin_",
    "base:regolith_",
    "base:slag_rock",
    "base:glassy_rock",
    "base:vacuum_dust",
    "base:clump_",
    "base:reef_",
    "base:realm_ground_",
    "base:specialty_near_",
    "base:specialty_far_",
    "base:specialty_deep_",
    "base:specialty_reef_",
    "base:specialty_realm_",
];

#[test]
fn every_breakable_block_drops_an_item() {
    let (_items, _) = default_items().unwrap();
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
        if OWNED_ELSEWHERE.iter().any(|x| def.name.contains(x))
            || APPEARANCE_ONLY.contains(&def.name.as_str())
            || NO_DROP.contains(&def.name.as_str())
        {
            continue;
        }
        #[cfg(feature = "farm")]
        if FARM_DYNAMIC_DROPS.contains(&def.name.as_str()) {
            continue;
        }
        #[cfg(not(feature = "factory"))]
        if REGION_OWNED.iter().any(|p| def.name.starts_with(p)) {
            continue;
        }
        // 整机的占位格：拆它就是拆整台，掉落记在主格上。
        if matches!(def.body, Some(mw_world::Body::Fill(_))) {
            continue;
        }
        // 设备部件的发光变体（`_ready`、`_lit`）拆下来是本名的物品。
        let base = def
            .name
            .strip_prefix("base:")
            .map(mw_world::glow::base_name)
            .and_then(|name| reg.lookup(&format!("base:{name}")));
        let bound = game
            .bindings()
            .item_of(id)
            .or_else(|| base.and_then(|b| game.bindings().item_of(b)));
        if bound.is_none() {
            missing.push(def.name.clone());
        }
    }
    assert!(missing.is_empty(), "拆了没有掉落的方块：{missing:?}");
}
