//! 只读外部加值钩子、耐久迟滞阈值与确定性触发哈希（不依赖 `mw-magic`）。

use crate::modifiers::{unbreaking_val, ArmorEnchantMod, ToolEnchantMod, WeaponEnchantMod};
use crate::rng::SplitMix64;
use crate::types::MAX_VEIN_CHAIN;

/// `curse_unstable` 词条暂停生效的剩余耐久阈值（千分比）。
pub const SUSPEND_BELOW_PERMILLE: u16 = 200;
/// `curse_unstable` 词条恢复激活的剩余耐久阈值（千分比）。
pub const RESUME_AT_PERMILLE: u16 = 500;

/// 判定带或不带 `curse_unstable` 的装备当前是否激活词条（含 200‰/500‰ 迟滞区间）。
pub const fn is_enchant_active(
    durability_permille: u16,
    was_suspended: bool,
    has_unstable: bool,
) -> bool {
    if !has_unstable {
        return true;
    }
    if durability_permille < SUSPEND_BELOW_PERMILLE {
        false
    } else if was_suspended {
        durability_permille >= RESUME_AT_PERMILLE
    } else {
        true
    }
}

/// 供上层玩法包（如未来谐质超限）叠加的只读外部加值，无需依赖 `mw-magic`。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ExternalBonuses {
    /// 挖掘速度额外加成（千分比）。
    pub speed_bonus_permille: i32,
    /// 额外连锁采掘格数（仍受全局硬上限 16 约束）。
    pub extra_vein_chain: u16,
    /// 额外护甲值。
    pub armor_bonus: u16,
    /// 额外武器伤害加成（千分比）。
    pub damage_bonus_permille: i32,
}

/// 统一只读视图，汇总工具、武器、护甲三类效果。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EnchantView {
    /// 工具效果视图。
    pub tool: ToolEnchantMod,
    /// 武器效果视图。
    pub weapon: WeaponEnchantMod,
    /// 护甲效果视图。
    pub armor: ArmorEnchantMod,
}

/// 将上层只读外部加值叠加至 [`EnchantView`]，不改写底座存档。
pub fn apply_external_bonuses(mut view: EnchantView, bonus: ExternalBonuses) -> EnchantView {
    view.tool.speed_bonus_permille = view
        .tool
        .speed_bonus_permille
        .saturating_add(bonus.speed_bonus_permille);
    if view.tool.vein_chain_limit > 0 {
        view.tool.vein_chain_limit = view
            .tool
            .vein_chain_limit
            .saturating_add(bonus.extra_vein_chain)
            .min(MAX_VEIN_CHAIN);
    }
    view.armor.armor_bonus = view.armor.armor_bonus.saturating_add(bonus.armor_bonus);
    view.weapon.damage_bonus_permille = view
        .weapon
        .damage_bonus_permille
        .saturating_add(bonus.damage_bonus_permille);
    view
}

/// 基于 `(world_seed, wear)` 的确定性 `unbreaking` 免耗判定（不写入 `ItemData`）。
pub fn unbreaking_skips_wear(world_seed: u64, wear: u32, level: u8) -> bool {
    let chance = unbreaking_val(level);
    if chance == 0 {
        return false;
    }
    let mut rng =
        SplitMix64::new(world_seed ^ (u64::from(wear).wrapping_mul(0x9e37_79b9_7f4a_7c15)));
    (rng.next_u64() % 1000) < u64::from(chance)
}

/// 基于 `(world_seed, block_pos)` 的确定性矿脉析出额外产出判定（不写入 `ItemData`）。
pub fn fortune_bonus_count(world_seed: u64, pos: [i32; 3], level: u8, has_greed: bool) -> u32 {
    let permille = u64::from(level) * 250 + if has_greed { 300 } else { 0 };
    if permille == 0 {
        return 0;
    }
    let mixed = world_seed
        ^ (u64::from(pos[0] as u32) << 32)
        ^ (u64::from(pos[1] as u32) << 16)
        ^ u64::from(pos[2] as u32);
    let mut rng = SplitMix64::new(mixed);
    let guaranteed = (permille / 1000) as u32;
    let rem = permille % 1000;
    guaranteed + u32::from((rng.next_u64() % 1000) < rem)
}
