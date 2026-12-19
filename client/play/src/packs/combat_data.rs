//! 战斗玩法包的常量、敌怪规格、物品/配方声明与武器伤害表。

use crate::pack::ActorTypeReg;
use mw_runtime::{ActorSpec, Residency};

/// 战斗玩法包的稳定唯一标识。
pub const COMBAT_PACK_ID: &str = "base:pack_combat";
/// 存档中保存敌怪生命、词缀与刷怪计数的域名称。
pub const COMBAT_STATE_DOMAIN: &str = "combat_state";
/// 敌对漫游者生物种类名称。
pub const MOB_WANDERER_KIND: &str = "base:mob_wanderer";
/// 木剑物品键名。
pub const WOODEN_SWORD: &str = "wooden_sword";
/// 铁剑物品键名。
pub const IRON_SWORD: &str = "iron_sword";
/// 骨头掉落物键名。
pub const BONE_ITEM: &str = "bone";

pub(crate) const FIST_DAMAGE: u32 = 1;
pub(crate) const WOODEN_SWORD_DAMAGE: u32 = 4;
pub(crate) const IRON_SWORD_DAMAGE: u32 = 7;
pub(crate) const BASE_MOB_HP: u32 = 10;
pub(crate) const BASE_MOB_DAMAGE: u32 = 2;
pub(crate) const MOB_AGGRO_RADIUS_MM: i64 = 12_000;
pub(crate) const MOB_ATTACK_RADIUS_MM: i64 = 1_800;
pub(crate) const MOB_ATTACK_COOLDOWN_MS: u64 = 1_000;
pub(crate) const MOB_CHASE_SPEED_MM_S: i64 = 2_200;
pub(crate) const SPAWN_INTERVAL_MS: u64 = 5_000;
pub(crate) const MAX_HOSTILE_MOBS: usize = 6;

pub(crate) const COMBAT_ITEMS_JSON: &str = r#"{
  "items": [
    {"key": "wooden_sword", "name": "木剑", "category": "tool", "max_stack": 1, "color": 10516544, "durability": 60},
    {"key": "iron_sword", "name": "铁剑", "category": "tool", "max_stack": 1, "color": 12895428, "durability": 250},
    {"key": "bone", "name": "骨头", "category": "material", "max_stack": 64, "color": 15263960}
  ]
}"#;

pub(crate) const COMBAT_RECIPES_JSON: &str = r#"{
  "recipes": [
    {
      "id": "wooden_sword",
      "station": "workbench",
      "shape": ["P", "P", "S"],
      "key": {"P": "plank", "S": "stick"},
      "output": {"item": "wooden_sword", "count": 1}
    },
    {
      "id": "iron_sword",
      "station": "workbench",
      "shape": ["I", "I", "S"],
      "key": {"I": "iron_ingot", "S": "stick"},
      "output": {"item": "iron_sword", "count": 1}
    }
  ]
}"#;

pub(crate) fn actor_regs() -> Vec<ActorTypeReg> {
    vec![ActorTypeReg {
        kind: MOB_WANDERER_KIND,
        spec: ActorSpec {
            half_width_mm: 350,
            height_mm: 1_800,
            speed_mm_s: 0,
            residency: Residency::Ephemeral,
        },
        // 熔岩橙红：一眼看出是敌怪，不会和石头、矿石混淆。
        tile_block: "base:lava",
    }]
}

pub(crate) fn weapon_damage(key: Option<&str>) -> u32 {
    match key {
        Some(IRON_SWORD) => IRON_SWORD_DAMAGE,
        Some(WOODEN_SWORD) => WOODEN_SWORD_DAMAGE,
        _ => FIST_DAMAGE,
    }
}
