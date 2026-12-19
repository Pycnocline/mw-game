//! 畜牧玩法包的常量、物种规格与物品/配方声明。

use crate::pack::ActorTypeReg;
use mw_husbandry::AnimalDef;
use mw_runtime::{ActorSpec, Residency};

/// 畜牧玩法包的稳定唯一标识。
pub const HUSBANDRY_PACK_ID: &str = "base:pack_husbandry";
/// 存档中保存畜栏与饲槽状态的域名称。
pub const HUSBANDRY_PENS_DOMAIN: &str = "husbandry_pens";
/// 饲槽方块名称。
pub const TROUGH_BLOCK: &str = "base:trough";
/// 围栏方块名称。
pub const PEN_FENCE_BLOCK: &str = "base:pen_fence";
/// 乳牛生物种类名称。
pub const ANIMAL_DAIRY_KIND: &str = "base:animal_dairy";
/// 家禽生物种类名称。
pub const ANIMAL_FOWL_KIND: &str = "base:animal_fowl";
/// 饲料物品键名。
pub const FODDER_ITEM: &str = "fodder";
/// 牛奶物品键名。
pub const MILK_ITEM: &str = "milk";
/// 鸡蛋物品键名。
pub const EGG_ITEM: &str = "egg";

pub(crate) const SPECIES_DAIRY: u16 = 0;
pub(crate) const SPECIES_FOWL: u16 = 1;
pub(crate) const PEN_CELLS: u32 = 32;
pub(crate) const PEN_BIND_RADIUS_MM: i64 = 16_000;
pub(crate) const FODDER_UNIT_MICRO: u32 = 2_000;

pub(crate) const HUSBANDRY_ITEMS_JSON: &str = r#"{
  "items": [
    {"key": "trough", "name": "饲槽", "category": "block", "max_stack": 64, "color": 9662020},
    {"key": "pen_fence", "name": "畜栏围栏", "category": "block", "max_stack": 64, "color": 10912340},
    {"key": "fodder", "name": "饲料", "category": "material", "max_stack": 64, "color": 12497240},
    {"key": "milk", "name": "牛奶", "category": "material", "max_stack": 16, "color": 15790320},
    {"key": "egg", "name": "鸡蛋", "category": "material", "max_stack": 16, "color": 15918020}
  ]
}"#;

pub(crate) const HUSBANDRY_RECIPES_JSON: &str = r#"{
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
    }
  ]
}"#;

pub(crate) fn animal_defs() -> Vec<AnimalDef> {
    vec![
        AnimalDef {
            id: "dairy".into(),
            cycle_ms: 10_000,
            feed_item: FODDER_ITEM.into(),
            feed_micro: 1_000,
            products: vec![(MILK_ITEM.into(), 1_000)],
            gestation_ms: 8_000,
            juvenile_ms: 6_000,
            cull: Vec::new(),
        },
        AnimalDef {
            id: "fowl".into(),
            cycle_ms: 8_000,
            feed_item: FODDER_ITEM.into(),
            feed_micro: 500,
            products: vec![(EGG_ITEM.into(), 1_000)],
            gestation_ms: 6_000,
            juvenile_ms: 4_000,
            cull: Vec::new(),
        },
    ]
}

pub(crate) fn actor_regs() -> Vec<ActorTypeReg> {
    vec![
        ActorTypeReg {
            kind: ANIMAL_DAIRY_KIND,
            spec: ActorSpec {
                half_width_mm: 450,
                height_mm: 1_400,
                speed_mm_s: 800,
                residency: Residency::Persistent,
            },
            tile_block: "base:clay",
        },
        ActorTypeReg {
            kind: ANIMAL_FOWL_KIND,
            spec: ActorSpec {
                half_width_mm: 250,
                height_mm: 600,
                speed_mm_s: 1_000,
                residency: Residency::Persistent,
            },
            tile_block: "base:sand",
        },
    ]
}

pub(crate) fn species_of_kind(kind: &str) -> Option<u16> {
    match kind {
        ANIMAL_DAIRY_KIND => Some(SPECIES_DAIRY),
        ANIMAL_FOWL_KIND => Some(SPECIES_FOWL),
        _ => None,
    }
}

pub(crate) fn kind_of_species(species: u16) -> Option<&'static str> {
    match species {
        SPECIES_DAIRY => Some(ANIMAL_DAIRY_KIND),
        SPECIES_FOWL => Some(ANIMAL_FOWL_KIND),
        _ => None,
    }
}

pub(crate) fn display_name(kind: &str) -> Option<String> {
    let key = match kind {
        ANIMAL_DAIRY_KIND => "play.husbandry.dairy",
        ANIMAL_FOWL_KIND => "play.husbandry.fowl",
        _ => return None,
    };
    Some(crate::i18n::tr(key))
}
