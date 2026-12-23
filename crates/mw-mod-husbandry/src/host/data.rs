//! 畜牧玩法包的常量、物品与配方声明、生物规格和方块登记。单机与服务端共用。

use mw_runtime::{ActorSpec, Residency};
use mw_world::{BlockDef, BlockRegistry, Registry, TextureLayout};

/// 畜牧玩法包的稳定唯一标识。
pub const HUSBANDRY_PACK_ID: &str = "base:pack_husbandry";
/// 存档中保存牧场状态的域名称。载荷与 `base:husbandry` v2 相同，加外层版本。目录存档域名不能含冒号。
pub const HUSBANDRY_DOMAIN: &str = "husbandry_state";
/// 旧版单机存档域，只读导入后不再写入。
pub const LEGACY_PENS_DOMAIN: &str = "husbandry_pens";
/// 饲槽方块名称。
pub const TROUGH_BLOCK: &str = "base:trough";
/// 围栏方块名称。
pub const PEN_FENCE_BLOCK: &str = "base:pen_fence";
/// 乳牛生物种类名称。
pub const ANIMAL_DAIRY_KIND: &str = "base:animal_dairy";
/// 家禽生物种类名称。
pub const ANIMAL_FOWL_KIND: &str = "base:animal_fowl";
/// 绒羊生物种类名称。
pub const ANIMAL_FLEECE_KIND: &str = "base:animal_fleece";
/// 饲料物品键名。
pub const FODDER_ITEM: &str = "fodder";
/// 牛奶物品键名。
pub const MILK_ITEM: &str = "milk";
/// 鸡蛋物品键名。
pub const EGG_ITEM: &str = "egg";
/// 绒毛物品键名。
pub const FLEECE_ITEM: &str = "fleece";
/// 空桶物品键名。
pub const BUCKET_ITEM: &str = "bucket";
/// 剪刀物品键名。
pub const SHEARS_ITEM: &str = "shears";
/// 打猎所得的生肉物品键名。
pub const RAW_MEAT_ITEM: &str = "raw_meat";

/// 打倒一只该物种掉落的生肉数；不是牲畜返回 `None`。
pub fn hunt_yield(species: &str) -> Option<u32> {
    match species {
        ANIMAL_DAIRY_KIND => Some(2),
        ANIMAL_FOWL_KIND => Some(1),
        ANIMAL_FLEECE_KIND => Some(2),
        _ => None,
    }
}

/// 饲槽物品键名，拆除饲槽时掉落。
pub const TROUGH_ITEM: &str = "trough";
/// 围栏物品键名。
pub const PEN_FENCE_ITEM: &str = "pen_fence";
/// 饲槽与围栏的拆除耗时，毫秒。
pub const BREAK_MS: u32 = 600;

/// 畜牧物品声明。
pub const ITEMS_JSON: &str = r#"{
  "items": [
    {"key": "trough", "name": "饲槽", "category": "block", "max_stack": 64, "color": 9662020},
    {"key": "pen_fence", "name": "畜栏围栏", "category": "block", "max_stack": 64, "color": 10912340},
    {"key": "fodder", "name": "饲料", "category": "material", "max_stack": 64, "color": 12497240},
    {"key": "milk", "name": "牛奶", "category": "material", "max_stack": 16, "color": 15790320, "food": {"satiety": 2, "groups": ["dairy"]}},
    {"key": "egg", "name": "鸡蛋", "category": "material", "max_stack": 16, "color": 15918020},
    {"key": "raw_meat", "name": "生肉", "category": "material", "max_stack": 64, "color": 13131610},
    {"key": "cooked_egg", "name": "煎蛋", "category": "other", "max_stack": 64, "color": 15974222, "food": {"satiety": 4, "groups": ["meat_egg"]}}
  ]
}"#;

/// 畜牧配方声明。
pub const RECIPES_JSON: &str = r#"{
  "recipes": [
    {
      "id": "trough",
      "station": "workbench",
      "shape": ["P P", "PPP"],
      "key": {"P": "plank"},
      "output": {"item": "trough", "count": 1}
    },
    {
      "id": "pen_fence",
      "station": "workbench",
      "shape": ["PSP", "PSP"],
      "key": {"P": "plank", "S": "stick"},
      "output": {"item": "pen_fence", "count": 3}
    },
    {
      "id": "fodder_from_fiber",
      "station": "hand",
      "shapeless": ["fiber", "fiber"],
      "output": {"item": "fodder", "count": 2}
    },
    {
      "id": "roast_meat_from_raw",
      "station": "furnace",
      "inputs": [{"item": "raw_meat", "count": 1}],
      "time_ms": 3000,
      "energy": 0,
      "output": {"item": "roast_meat", "count": 1}
    },
    {
      "id": "cooked_egg",
      "station": "furnace",
      "inputs": [{"item": "egg", "count": 1}],
      "time_ms": 3000,
      "energy": 0,
      "output": {"item": "cooked_egg", "count": 1}
    }
  ]
}"#;

/// 绒毛物品声明，仅在物品表中尚未登记 `fleece` 时追加。
pub const FLEECE_ITEM_JSON: &str = r#"{
  "items": [
    {"key": "fleece", "name": "绒毛", "category": "material", "max_stack": 64, "color": 15657704}
  ]
}"#;

/// 绒毛手工配方声明，仅在 `fleece` 与 `fiber` 都已登记时追加。
pub const FLEECE_RECIPES_JSON: &str = r#"{
  "recipes": [
    {
      "id": "fleece_to_fiber",
      "station": "hand",
      "shapeless": ["fleece"],
      "output": {"item": "fiber", "count": 2}
    }
  ]
}"#;

/// 牲畜自己走动时的半身宽与平时步速（毫米每秒）；不是牲畜返回 `None`。
pub fn walker(species: &str) -> Option<(i32, i64)> {
    actor_specs()
        .into_iter()
        .find(|(name, _)| *name == species)
        .map(|(_, s)| (s.half_width_mm, i64::from(s.speed_mm_s)))
}

/// 牧场三个物种的生物规格，顺序与登记顺序一致：乳牛、家禽、绒羊。
pub fn actor_specs() -> [(&'static str, ActorSpec); 3] {
    [
        (
            ANIMAL_DAIRY_KIND,
            ActorSpec {
                half_width_mm: 450,
                height_mm: 1_400,
                speed_mm_s: 800,
                residency: Residency::Persistent,
            },
        ),
        (
            ANIMAL_FOWL_KIND,
            ActorSpec {
                half_width_mm: 250,
                height_mm: 600,
                speed_mm_s: 1_000,
                residency: Residency::Persistent,
            },
        ),
        (
            ANIMAL_FLEECE_KIND,
            ActorSpec {
                half_width_mm: 350,
                height_mm: 1_050,
                speed_mm_s: 850,
                residency: Residency::Persistent,
            },
        ),
    ]
}

/// 两种方块各占自己的贴图槽：共用一个编号时，画面上全是同一张贴图。
fn block_defs(registry: &Registry) -> Result<[BlockDef; 2], String> {
    let mut slots = registry.texture_slots();
    let mut trough = slots.solid(TROUGH_BLOCK, TextureLayout::Cube)?;
    trough.usable = true;
    trough.break_ms = BREAK_MS;
    let mut fence = slots.solid(PEN_FENCE_BLOCK, TextureLayout::Cube)?;
    fence.opaque = false;
    fence.break_ms = BREAK_MS;
    Ok([trough, fence])
}

/// 登记饲槽与围栏方块。
pub fn register_blocks(registry: &mut Registry) -> Result<(), String> {
    for def in block_defs(registry)? {
        registry.register(def)?;
    }
    Ok(())
}

/// 补登记缺少的畜牧方块，已有的保留原编号。返回新登记的个数。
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
