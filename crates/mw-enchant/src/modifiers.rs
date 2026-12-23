//! 只读词条效果汇总（外部加值钩子与确定性触发哈希见 `hooks`）。

use crate::synergy::{active_synergies, has_synergy, SynergyId};
use crate::types::{EnchantData, EnchantEntry, MAX_VEIN_CHAIN};

pub use crate::hooks::{
    apply_external_bonuses, fortune_bonus_count, is_enchant_active, unbreaking_skips_wear,
    EnchantView, ExternalBonuses, RESUME_AT_PERMILLE, SUSPEND_BELOW_PERMILLE,
};

/// 供玩法包或界面读取的工具词条汇总效果（纯整数）。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ToolEnchantMod {
    /// 挖掘速度加成（千分比）。
    pub speed_bonus_permille: i32,
    /// 连锁采掘上限（0 表示未启用；含加值后硬上限 16）。
    pub vein_chain_limit: u16,
    /// 范围施工等级（0 无，1 为 `3×1`，2 为 `3×3`）。
    pub area_work_level: u8,
    /// 自动熔炼。
    pub auto_smelt: bool,
    /// 精准塑形。
    pub silk_shape: bool,
    /// 矿脉析出等效额外产出（千分比）。
    pub fortune_permille: u16,
    /// 采掘修补间隔（0 表示未启用）。
    pub dig_mend_interval: u8,
    /// 坚韧加固免耗概率（千分比）。
    pub unbreaking_permille: u16,
    /// 磁吸拾取半径（格）。
    pub magnet_radius: u8,
    /// 灵魂绑定。
    pub soul_anchor: bool,
    /// 是否携带炙脉狂涌禁忌。
    pub overheat_curse: bool,
    /// 是否携带贪婪回噬禁忌（额外历练加成 250‰）。
    pub greed_xp_bonus_permille: u16,
    /// 激活的共鸣列表。
    pub synergies: Vec<SynergyId>,
}

/// 供玩法包或战斗读取的武器词条汇总效果（待 `WeaponSpec` 落地后接线）。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WeaponEnchantMod {
    /// 基础伤害加成（千分比）。
    pub damage_bonus_permille: i32,
    /// 回声打击第二段伤害（千分比；共鸣时提升为 650‰）。
    pub echo_damage_permille: u16,
    /// 动能突进冷却毫秒（0 表示未启用）。
    pub dash_cooldown_ms: u32,
    /// 横扫目标数量。
    pub sweep_targets: u8,
    /// 横扫伤害比例（千分比）。
    pub sweep_permille: u16,
    /// 余烬灼烧秒数。
    pub ember_seconds: u8,
    /// 破锋穿甲削减护甲点数。
    pub armor_pierce: u8,
    /// 远矢初速/射程加成（千分比）。
    pub volley_permille: u16,
    /// 远矢额外穿透轻目标数。
    pub volley_pierce: u8,
    /// 耐久磨损倍率（裂甲强击为 2，否则 1）。
    pub wear_multiplier: u8,
    /// 坚韧加固免耗概率（千分比）。
    pub unbreaking_permille: u16,
    /// 灵魂绑定。
    pub soul_anchor: bool,
    /// 激活的共鸣列表。
    pub synergies: Vec<SynergyId>,
}

/// 供护甲系统（衔接 #2732）读取的单件护甲词条汇总效果。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ArmorEnchantMod {
    /// 额外护甲值（汇入 `eff_m` 前叠加，仍受 #2732 `20_000` 上限封顶）。
    pub armor_bonus: u16,
    /// 额外击退抗性（千分比）。
    pub knockback_resistance_permille: u16,
    /// 移动速度加成（千分比）。
    pub move_speed_permille: i32,
    /// 跳跃初速度偏移（千分比，沉渊重锚为 `-120`）。
    pub jump_permille: i32,
    /// 坠落伤害减免（千分比）。
    pub fall_reduction_permille: u16,
    /// 踏水凝冰半径（格）。
    pub frost_radius: u8,
    /// 踏熔接触熔岩减伤（千分比；共鸣时 1000 免疫）。
    pub magma_reduction_permille: u16,
    /// 反震护盾冷却毫秒（0 表示未启用）。
    pub shock_cooldown_ms: u32,
    /// 荆棘反伤点数。
    pub thorn_damage: u8,
    /// 水下屏息延长（千分比）。
    pub breath_bonus_permille: u16,
    /// 坚韧加固免耗概率（千分比）。
    pub unbreaking_permille: u16,
    /// 磁吸拾取半径（格）。
    pub magnet_radius: u8,
    /// 灵魂绑定。
    pub soul_anchor: bool,
    /// 激活的共鸣列表。
    pub synergies: Vec<SynergyId>,
}

fn level(entries: &[EnchantEntry], id: &str) -> u8 {
    entries.iter().find(|e| e.id == id).map_or(0, |e| e.level)
}

pub(crate) fn unbreaking_val(lv: u8) -> u16 {
    match lv {
        1 => 250,
        2 => 400,
        3 => 500,
        _ => 0,
    }
}

/// 从 [`EnchantData`] 汇总工具词条效果（未知 ID 与高版本数据自动跳过）。
pub fn summarize_tool(data: &EnchantData) -> ToolEnchantMod {
    if data.version != crate::types::ENCH_VERSION {
        return ToolEnchantMod::default();
    }
    let e = &data.entries;
    let syn = active_synergies(e);
    let mut m = ToolEnchantMod {
        speed_bonus_permille: match level(e, "quick_hand") {
            1 => 200,
            2 => 350,
            3 => 500,
            _ => 0,
        },
        vein_chain_limit: match level(e, "vein_chain") {
            1 => 4,
            2 => 8,
            3 => 12,
            _ => 0,
        },
        area_work_level: level(e, "area_work"),
        auto_smelt: level(e, "auto_smelt") > 0,
        silk_shape: level(e, "silk_shape") > 0,
        fortune_permille: u16::from(level(e, "fortune_ore")).saturating_mul(250),
        dig_mend_interval: match level(e, "dig_mend") {
            1 => 8,
            2 => 6,
            _ => 0,
        },
        unbreaking_permille: unbreaking_val(level(e, "unbreaking")),
        magnet_radius: match level(e, "magnet_pull") {
            1 => 3,
            2 => 5,
            _ => 0,
        },
        soul_anchor: level(e, "soul_anchor") > 0,
        overheat_curse: level(e, "curse_overheat") > 0,
        greed_xp_bonus_permille: if level(e, "curse_greed") > 0 { 250 } else { 0 },
        synergies: syn,
    };
    if m.overheat_curse {
        m.speed_bonus_permille += 400;
        if m.vein_chain_limit > 0 {
            m.vein_chain_limit = (m.vein_chain_limit + 2).min(MAX_VEIN_CHAIN);
        }
    }
    if level(e, "curse_greed") > 0 {
        m.fortune_permille = m.fortune_permille.saturating_add(300);
    }
    if has_synergy(&m.synergies, SynergyId::VeinSilk) && m.vein_chain_limit > 0 {
        m.vein_chain_limit = (m.vein_chain_limit + 2).min(MAX_VEIN_CHAIN);
    }
    if has_synergy(&m.synergies, SynergyId::EarthMend) && m.dig_mend_interval > 0 {
        m.dig_mend_interval = 4;
    }
    m
}

/// 从 [`EnchantData`] 汇总武器词条效果。
pub fn summarize_weapon(data: &EnchantData) -> WeaponEnchantMod {
    if data.version != crate::types::ENCH_VERSION {
        return WeaponEnchantMod::default();
    }
    let e = &data.entries;
    let syn = active_synergies(e);
    let mut echo = match level(e, "echo_strike") {
        1 => 300,
        2 => 450,
        _ => 0,
    };
    if echo > 0 && has_synergy(&syn, SynergyId::EchoDash) {
        echo = 650;
    }
    let brittle = level(e, "curse_brittle") > 0;
    WeaponEnchantMod {
        damage_bonus_permille: if brittle { 350 } else { 0 },
        echo_damage_permille: echo,
        dash_cooldown_ms: match level(e, "kinetic_dash") {
            1 => 3000,
            2 => 2200,
            _ => 0,
        },
        sweep_targets: match level(e, "arc_sweep") {
            1 => 2,
            2 => 3,
            _ => 0,
        },
        sweep_permille: match level(e, "arc_sweep") {
            1 => 400,
            2 => 550,
            _ => 0,
        },
        ember_seconds: if level(e, "ember_edge") > 0 { 3 } else { 0 },
        armor_pierce: level(e, "keen_pierce").saturating_mul(2),
        volley_permille: u16::from(level(e, "far_volley")).saturating_mul(150),
        volley_pierce: level(e, "far_volley"),
        wear_multiplier: if brittle { 2 } else { 1 },
        unbreaking_permille: unbreaking_val(level(e, "unbreaking")),
        soul_anchor: level(e, "soul_anchor") > 0,
        synergies: syn,
    }
}

/// 从 [`EnchantData`] 汇总单件护甲词条效果。
pub fn summarize_armor(data: &EnchantData) -> ArmorEnchantMod {
    if data.version != crate::types::ENCH_VERSION {
        return ArmorEnchantMod::default();
    }
    let e = &data.entries;
    let syn = active_synergies(e);
    let heavy = level(e, "curse_heavy") > 0;
    let mut magma_red = u16::from(level(e, "magma_walk")).saturating_mul(300);
    if has_synergy(&syn, SynergyId::FrostMagma) {
        magma_red = 1000;
    }
    ArmorEnchantMod {
        armor_bonus: u16::from(level(e, "ward_shell")) + if heavy { 2 } else { 0 },
        knockback_resistance_permille: if heavy { 250 } else { 0 },
        move_speed_permille: i32::from(level(e, "gale_step")) * 120,
        jump_permille: if heavy { -120 } else { 0 },
        fall_reduction_permille: u16::from(level(e, "feather_drop")).saturating_mul(250),
        frost_radius: level(e, "frost_stride"),
        magma_reduction_permille: magma_red,
        shock_cooldown_ms: match level(e, "shock_ward") {
            1 => 4000,
            2 => 2500,
            _ => 0,
        },
        thorn_damage: level(e, "thorn_shell"),
        breath_bonus_permille: u16::from(level(e, "aqua_breath")).saturating_mul(500),
        unbreaking_permille: unbreaking_val(level(e, "unbreaking")),
        magnet_radius: match level(e, "magnet_pull") {
            1 => 3,
            2 => 5,
            _ => 0,
        },
        soul_anchor: level(e, "soul_anchor") > 0,
        synergies: syn,
    }
}
