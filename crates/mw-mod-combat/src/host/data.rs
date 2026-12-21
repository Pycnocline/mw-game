//! 战斗玩法包的常量、敌怪规格、物品与配方声明和武器伤害表。

use mw_runtime::{ActorSpec, Residency};

/// 存档中保存敌怪生命、词缀与刷怪计数的域名称。
pub const COMBAT_STATE_DOMAIN: &str = "combat_state";
/// 敌对漫游者生物种类名称。
pub const MOB_WANDERER_KIND: &str = "base:mob_wanderer";
/// 远程骷髅类敌怪的种类名：沿用怪物表里“远程”变体的编号，保持表不变。
pub const MOB_ARCHER_KIND: &str = "base:mob_wanderer_ranged";
/// 震荡者：近身自爆、只把附近的生物震开，不伤人、不破坏方块。
pub const MOB_SHOCKER_KIND: &str = crate::later::SHOCKER_KIND;
/// 瞬移幼体：中立，不攻击玩家；只把附近的震荡者推开，受袭后瞬移躲开，不造成伤害。
pub const MOB_BLINKER_KIND: &str = crate::later::BLINKER_KIND;
/// 所有敌怪种类：近战僵尸类、远程骷髅类、震荡者、瞬移幼体；只能在末尾追加，顺序决定生物编号。
pub const MOB_KINDS: [&str; 4] = [
    MOB_WANDERER_KIND,
    MOB_ARCHER_KIND,
    MOB_SHOCKER_KIND,
    MOB_BLINKER_KIND,
];
/// 震荡者掉落物键名。
pub const SHOCK_POWDER_ITEM: &str = "shock_powder";
/// 击倒震荡者掉落的震荡粉数量（待平衡）。
pub const SHOCK_POWDER_COUNT: u32 = 1;
/// 刷怪时出震荡者的百分比，在骷髅之外的结果里再掷（待平衡）。
pub const SHOCKER_SPAWN_PERCENT: u32 = 12;
/// 刷怪时出瞬移幼体的百分比，在震荡者之外的结果里再掷（待平衡）。
pub const BLINKER_SPAWN_PERCENT: u32 = 8;
/// 瞬移幼体受袭后水平瞬移的最大格数（待平衡）。
pub const BLINK_MAX_CELLS: u32 = 4;
/// 瞬移幼体把附近震荡者推开的格数（待平衡）。
pub const BLINKER_PUSH_CELLS: i32 = 2;
/// 震荡者自爆的作用半径（格，待平衡）。
pub const SHOCK_RADIUS: u32 = 4;
/// 自爆时每个生物在水平每轴最多被震开的格数（待平衡）。
pub const SHOCK_MAX_SHIFT: u32 = 3;
/// 木剑物品键名。
pub const WOODEN_SWORD: &str = "wooden_sword";
/// 铁剑物品键名。
pub const IRON_SWORD: &str = "iron_sword";
/// 骨头掉落物键名。
pub const BONE_ITEM: &str = "bone";

/// 空手伤害。
pub const FIST_DAMAGE: u32 = 1;
/// 木剑伤害。
pub const WOODEN_SWORD_DAMAGE: u32 = 4;
/// 铁剑伤害。
pub const IRON_SWORD_DAMAGE: u32 = 7;
/// 普通敌怪的基础生命。
pub const BASE_MOB_HP: u32 = 10;
/// 敌怪每次近战的基础伤害。
pub const BASE_MOB_DAMAGE: u32 = 2;
/// 敌怪开始追击的距离（毫米）。
pub const MOB_AGGRO_RADIUS_MM: i64 = 12_000;
/// 敌怪近战触及的距离（毫米）。
pub const MOB_ATTACK_RADIUS_MM: i64 = 1_800;
/// 敌怪两次近战之间的冷却（毫秒）。
pub const MOB_ATTACK_COOLDOWN_MS: u64 = 1_000;
/// 敌怪追击速度（毫米每秒）。
pub const MOB_CHASE_SPEED_MM_S: i64 = 2_200;
/// 远程敌怪射击的最远距离（毫米）。
pub const ARCHER_RANGE_MM: i64 = 9_000;
/// 远程敌怪愿意站定的最近距离（毫米），更近就后退。
pub const ARCHER_HOLD_MIN_MM: i64 = 5_000;
/// 远程敌怪愿意站定的最远距离（毫米），更远就靠近。
pub const ARCHER_HOLD_MAX_MM: i64 = 8_000;
/// 远程敌怪两次射击之间的冷却（毫秒）。
pub const ARCHER_COOLDOWN_MS: u64 = 2_000;
/// 刷怪时出骷髅类的百分比。
pub const ARCHER_SPAWN_PERCENT: u32 = 35;
/// 两次刷怪之间的最短间隔（毫秒）。
pub const SPAWN_INTERVAL_MS: u64 = 5_000;
/// 同时存在的敌怪上限。
pub const MAX_HOSTILE_MOBS: usize = 6;

/// 敌怪的生物规格。移动由玩法包接管，所以被动速度为 0；默认是临时个体，精英另按个体改为常驻。
pub const MOB_SPEC: ActorSpec = ActorSpec {
    half_width_mm: 350,
    height_mm: 1_800,
    speed_mm_s: 0,
    residency: Residency::Ephemeral,
};

/// 战斗包的物品声明。
pub const COMBAT_ITEMS_JSON: &str = r#"{
  "items": [
    {"key": "wooden_sword", "name": "木剑", "category": "tool", "max_stack": 1, "color": 10516544, "durability": 60},
    {"key": "iron_sword", "name": "铁剑", "category": "tool", "max_stack": 1, "color": 12895428, "durability": 250},
    {"key": "bone", "name": "骨头", "category": "material", "max_stack": 64, "color": 15263960}
  ]
}"#;

/// 战斗包的配方声明。
pub const COMBAT_RECIPES_JSON: &str = r#"{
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

/// 手持物品对应的单次攻击伤害。
pub fn weapon_damage(key: Option<&str>) -> u32 {
    match key {
        Some(IRON_SWORD) => IRON_SWORD_DAMAGE,
        Some(WOODEN_SWORD) => WOODEN_SWORD_DAMAGE,
        _ => FIST_DAMAGE,
    }
}
