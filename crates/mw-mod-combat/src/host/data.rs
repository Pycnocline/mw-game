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
/// 工作犬：可驯服、不攻击、不会死亡，只吠叫提示敌人方位；不在敌怪种类表里，由 [`ACTOR_KINDS`] 一并登记。
pub const HOUND_KIND: &str = crate::later::HOUND_KIND;
/// 战斗包登记的全部生物种类：敌怪在前（顺序即编号），工作犬追加在末尾。
pub const ACTOR_KINDS: [&str; 5] = [
    MOB_WANDERER_KIND,
    MOB_ARCHER_KIND,
    MOB_SHOCKER_KIND,
    MOB_BLINKER_KIND,
    HOUND_KIND,
];
/// 驯服工作犬喂的物品键名（物品表里的 `base:fat`）。
pub const HOUND_TAME_ITEM: &str = "fat";
/// 刷怪时出工作犬的百分比，在瞬移幼体之外的结果里再掷（待平衡）。
pub const HOUND_SPAWN_PERCENT: u32 = 3;
/// 同时存在的工作犬上限（待平衡）。
pub const MAX_HOUNDS: usize = 4;
/// 工作犬离主人超过这么多格才开始跟随（待平衡，设计没给跟随距离）。
pub const HOUND_FOLLOW_CELLS: i64 = 3;
/// 工作犬跟随时每走一格的间隔（毫秒，待平衡）。
pub const HOUND_STEP_MS: u64 = 500;
/// 同一只工作犬两次吠叫之间的最短间隔（毫秒，待平衡）。
pub const HOUND_BARK_GAP_MS: u64 = 5_000;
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
/// 敌怪每隔这么久行动一次（游戏毫秒），时刻对齐到它的整数倍。按画面的帧来走，每帧的取整误差会让
/// 高帧率下的敌怪更慢，出手和刷怪的时刻也会随帧率变。
pub const MOB_STEP_MS: u64 = 50;
/// 一次最多补这么多步，更早的跳过：睡觉、卡顿之后敌怪不会一口气走完欠下的路。
pub const MOB_MAX_STEPS: u64 = 20;
/// 敌怪开始追击的距离（毫米）。
pub const MOB_AGGRO_RADIUS_MM: i64 = 12_000;
/// 敌怪近战触及的距离（毫米）。
pub const MOB_ATTACK_RADIUS_MM: i64 = 1_800;
/// 敌怪两次近战之间的冷却（毫秒）。
pub const MOB_ATTACK_COOLDOWN_MS: u64 = 1_000;
/// 敌怪闲逛速度（毫米每秒，待平衡）。
pub const MOB_WANDER_SPEED_MM_S: i64 = 900;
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
/// 临时敌怪开始累计远离消失计时的三维距离阈值（毫米，32 格）。
pub const MOB_DESPAWN_IDLE_MM: i64 = 32_000;
/// 刷怪名额统计半径（毫米，64 格）：只统计目标玩家此三维距离内的活跃敌怪。
pub const MOB_CAP_RADIUS_MM: i64 = 64_000;
/// 临时敌怪立即消失的三维距离阈值（毫米，128 格）。
pub const MOB_DESPAWN_FAR_MM: i64 = 128_000;
/// 临时敌怪远离超过 [`MOB_DESPAWN_IDLE_MM`] 后，开始掷骰消失前须累计的游戏时间（毫秒，30 秒）。
pub const MOB_DESPAWN_DELAY_MS: u64 = 30_000;
/// 临时敌怪达到 [`MOB_DESPAWN_DELAY_MS`] 后，每隔该游戏时间掷骰判定一次（毫秒，1 秒）。
pub const MOB_DESPAWN_CHECK_MS: u64 = 1_000;
/// 临时敌怪每次远离消失掷骰的移除概率分母（1/40）。
pub const MOB_DESPAWN_CHANCE_DENOM: u32 = 40;

/// 敌怪的生物规格。移动由玩法包接管，所以被动速度为 0；默认是临时个体，精英另按个体改为常驻。
pub const MOB_SPEC: ActorSpec = ActorSpec {
    half_width_mm: 350,
    height_mm: 1_800,
    speed_mm_s: 0,
    residency: Residency::Ephemeral,
};

/// 工作犬的规格：比敌怪矮，点选框贴着狗的身形。
pub const HOUND_SPEC: ActorSpec = ActorSpec {
    half_width_mm: 400,
    height_mm: 1_100,
    ..MOB_SPEC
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

/// 铁剑击退参数：比木剑略强。
pub const IRON_SWORD_KNOCKBACK: mw_combat::KnockbackProfile = mw_combat::KnockbackProfile {
    horiz_mm_s: 6_800,
    vert_mm_s: 3_000,
    sprint_horiz_mm_s: 2_000,
};

/// 手持物品对应的基础击退参数（数据驱动，默认约水平 6 m/s、竖直 3.5 m/s）。
pub fn weapon_knockback(key: Option<&str>) -> mw_combat::KnockbackProfile {
    match key {
        Some(IRON_SWORD) => IRON_SWORD_KNOCKBACK,
        _ => mw_combat::DEFAULT_WEAPON_KNOCKBACK,
    }
}
