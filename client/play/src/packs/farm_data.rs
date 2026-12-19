//! 农耕玩法包的常量、作物表、物品/配方声明与气候/灌溉采样辅助。

use mw_genome::Climate;
use mw_world::{BlockAccess, BlockPos, BlockRegistry, Registry, World};
use mw_worldgen::climate::{ClimateSource, LatticeClimate};

/// 农耕玩法包的稳定唯一标识。
pub const FARM_PACK_ID: &str = "base:pack_farm";
/// 存档中保存农田与作物状态的域名称。
pub const FARM_PLOTS_DOMAIN: &str = "farm_plots";
/// 耕地方块名称。
pub const FARMLAND_BLOCK: &str = "base:farmland";
/// 小麦 1~4 阶段生长方块名称。
pub const CROP_STAGE_BLOCKS: [&str; 4] = [
    "base:crop_wheat_s1",
    "base:crop_wheat_s2",
    "base:crop_wheat_s3",
    "base:crop_wheat_s4",
];
/// 小麦种子物品键名。
pub const SEED_WHEAT: &str = "seed_wheat";
/// 小麦收获物物品键名。
pub const PRODUCE_WHEAT: &str = "produce_wheat";
/// 木锄物品键名。
pub const WOODEN_HOE: &str = "wooden_hoe";

pub(crate) const WATER_RADIUS: i32 = 4;

pub(crate) const WHEAT_CROP_JSON: &str = r#"{
  "crops": [
    {
      "id": "wheat",
      "temp": 2,
      "temp_tol": 2,
      "humid": 1,
      "humid_tol": 1,
      "stages": 4,
      "stage_ms": 10000,
      "rate_milli": 2000,
      "produce": "produce_wheat"
    }
  ]
}"#;

pub(crate) const FARM_ITEMS_JSON: &str = r#"{
  "items": [
    {"key": "seed_wheat", "name": "小麦种子", "category": "material", "max_stack": 64, "color": 11579472},
    {"key": "produce_wheat", "name": "小麦", "category": "material", "max_stack": 64, "color": 14467160},
    {"key": "wooden_hoe", "name": "木锄", "category": "tool", "max_stack": 1, "color": 10516544, "durability": 60}
  ]
}"#;

pub(crate) const FARM_RECIPES_JSON: &str = r#"{
  "recipes": [
    {
      "id": "wooden_hoe",
      "station": "workbench",
      "shape": ["PP", " S", " S"],
      "key": {"P": "plank", "S": "stick"},
      "output": {"item": "wooden_hoe", "count": 1}
    },
    {
      "id": "seed_wheat_from_wheat",
      "station": "hand",
      "shapeless": ["produce_wheat"],
      "output": {"item": "seed_wheat", "count": 2}
    }
  ]
}"#;

/// 将世界生成格网气候映射为 `mw_genome::Climate`（温度 0..=4，湿度 0..=2）。
pub(crate) fn climate_at(seed: i64, pos: BlockPos) -> Climate {
    let lattice = LatticeClimate::default();
    let (temp_tier, humid_tier) = lattice.tiers(seed, i64::from(pos.x), i64::from(pos.z));
    let temp = temp_tier.min(4) as u8;
    let humid = match humid_tier {
        0 | 1 => 0,
        2 => 1,
        _ => 2,
    };
    Climate { temp, humid }
}

/// 检查耕地周围水平 4 格内（高度差 ±1）是否有水方块，或正在较强降雨。
pub(crate) fn is_watered(
    world: &World,
    registry: &Registry,
    pos: BlockPos,
    wet_rain: bool,
) -> bool {
    if wet_rain {
        return true;
    }
    for dy in -1..=1 {
        for dz in -WATER_RADIUS..=WATER_RADIUS {
            for dx in -WATER_RADIUS..=WATER_RADIUS {
                let p = pos.offset([dx, dy, dz]);
                let Some(block) = world.block(p) else {
                    continue;
                };
                if let Some(def) = registry.def(block) {
                    if def.liquid && !def.name.contains("lava") {
                        return true;
                    }
                }
            }
        }
    }
    false
}
