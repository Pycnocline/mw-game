//! 农耕玩法包的常量、作物表、物品与配方声明、气候映射和方块登记。单机与服务端共用。

use super::crops::{crop_blocks, crop_of_block};
use super::sapling::sapling_blocks;
use mw_genome::Climate;
use mw_world::{BlockDef, BlockPos, BlockRegistry, Registry, TextureLayout};
use mw_worldgen::climate::{ClimateSource, LatticeClimate};

/// 农耕玩法包的稳定唯一标识。
pub const FARM_PACK_ID: &str = "base:pack_farm";
/// 存档中保存农田与作物状态的域名称。
pub const FARM_PLOTS_DOMAIN: &str = "farm_plots";
/// 空作物架方块名称。
pub const CROP_STICK_BLOCK: &str = "base:crop_stick_double";
/// 作物架物品键名。
pub const CROP_STICK: &str = "crop_stick";
/// 结着果的野浆果丛方块名称（世界生成，见 `mw-worldgen`）。
pub const BERRY_BUSH: &str = "base:wild_berry_bush";
/// 刚采过、还在结果的野浆果丛方块名称。
pub const BERRY_BUSH_PICKED: &str = "base:wild_berry_bush_picked";
/// 每次从野浆果丛采下的浆果数。
pub const BERRIES_PER_PICK: u32 = 3;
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
/// 堆肥物品键名：给种着作物的耕地补养分。
pub const COMPOST: &str = "compost";

/// 农耕物品声明。
pub const FARM_ITEMS_JSON: &str = r#"{
  "items": [
    {"key": "seed_wheat", "name": "小麦种子", "category": "material", "max_stack": 64, "color": 11579472},
    {"key": "produce_wheat", "name": "小麦", "category": "material", "max_stack": 64, "color": 14467160},
    {"key": "bread", "name": "面包", "category": "other", "max_stack": 64, "color": 13146700, "food": {"satiety": 5, "groups": ["grain"]}},
    {"key": "crop_stick", "name": "作物架", "category": "material", "max_stack": 64, "color": 10516544},
    {"key": "compost", "name": "堆肥", "category": "material", "max_stack": 64, "color": 6045747},
    {"key": "sapling_oak", "name": "橡树苗", "category": "material", "max_stack": 64, "color": 5212224},
    {"key": "sapling_birch", "name": "桦树苗", "category": "material", "max_stack": 64, "color": 7323722},
    {"key": "sapling_pine", "name": "松树苗", "category": "material", "max_stack": 64, "color": 3107386},
    {"key": "sapling_steam", "name": "蒸汽树苗", "category": "material", "max_stack": 64, "color": 10135722},
    {"key": "wooden_hoe", "name": "木锄", "category": "tool", "max_stack": 1, "color": 10516544, "durability": 60}
  ]
}"#;

/// 农耕配方声明。
pub const FARM_RECIPES_JSON: &str = r#"{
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
    },
    {
      "id": "crop_stick",
      "station": "hand",
      "shapeless": ["stick", "stick"],
      "output": {"item": "crop_stick", "count": 1}
    },
    {
      "id": "bread",
      "station": "workbench",
      "shape": ["WWW"],
      "key": {"W": "produce_wheat"},
      "output": {"item": "bread", "count": 1}
    },
    {
      "id": "compost",
      "station": "hand",
      "shapeless": ["fiber", "fiber", "fiber", "fiber"],
      "output": {"item": "compost", "count": 1}
    }
  ]
}"#;

/// 将世界生成格网气候映射为 `mw_genome::Climate`（温度 0..=4，湿度 0..=2）。
pub fn climate_at(seed: i64, pos: BlockPos) -> Climate {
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

/// 每种方块各占自己的贴图槽：共用一个编号时，画面上全是同一张贴图。
fn block_defs(registry: &Registry) -> Result<Vec<BlockDef>, String> {
    let mut slots = registry.texture_slots();
    // 耕地三张贴图：侧面、底面和翻过的顶面，正面那一槽让给底面。
    let mut farmland = slots.solid(FARMLAND_BLOCK, TextureLayout::Faced)?;
    let [side, _, top, _, bottom, _] = farmland.textures;
    farmland.textures = [side, side, top, bottom, side, side];
    farmland.usable = true;
    farmland.break_ms = 600;
    let mut defs = vec![farmland];
    for name in crop_blocks() {
        let mut crop = slots.solid(name, TextureLayout::Cube)?;
        crop.solid = false;
        crop.opaque = false;
        crop.waving = true;
        crop.usable = true;
        crop.break_ms = 0;
        defs.push(crop);
    }
    for name in sapling_blocks() {
        let mut sapling = slots.solid(name, TextureLayout::Cube)?;
        sapling.solid = false;
        sapling.opaque = false;
        sapling.needs_support = true;
        sapling.break_ms = 0;
        defs.push(sapling);
    }
    // 排在最后：前面各方块的相对编号保持不变。
    let mut stick = slots.solid(CROP_STICK_BLOCK, TextureLayout::Cube)?;
    stick.solid = false;
    stick.opaque = false;
    stick.usable = true;
    stick.break_ms = 0;
    defs.push(stick);
    let mut picked = slots.solid(BERRY_BUSH_PICKED, TextureLayout::Cube)?;
    picked.solid = false;
    picked.opaque = false;
    picked.waving = true;
    picked.break_ms = 0;
    defs.push(picked);
    Ok(defs)
}

/// 登记耕地、各作物的四个外观阶段与树苗方块。已登记的名称会报错，调用方先查名再登记。
pub fn register_blocks(registry: &mut Registry) -> Result<(), String> {
    for def in block_defs(registry)? {
        registry.register(def)?;
    }
    Ok(())
}

/// 补登记缺少的农耕方块，已有的保留原编号。返回新登记的个数。
pub fn ensure_blocks(registry: &mut Registry) -> Result<usize, String> {
    let mut added = 0;
    for def in block_defs(registry)? {
        if registry.lookup(&def.name).is_none() {
            registry.register(def)?;
            added += 1;
        }
    }
    Ok(added)
}

/// 任一露天作物的阶段方块对应的外观阶段（1 到 4）。
pub fn crop_stage_of(name: &str) -> Option<u8> {
    crop_of_block(name).map(|(_, stage)| stage)
}

/// 与 `name` 同一种作物、外观阶段 `stage`（夹到 1 到 4）的方块名称。
pub fn stage_block_name(name: &str, stage: u8) -> Option<&'static str> {
    let (crop, _) = crop_of_block(name)?;
    Some(crop.blocks[usize::from(stage.clamp(1, 4)) - 1])
}

/// 耕地坐标在命令里的写法。
pub fn cell_arg(pos: BlockPos) -> String {
    format!("{},{},{}", pos.x, pos.y, pos.z)
}
