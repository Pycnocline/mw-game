//! 铭刻、融合费用公式与校验、铭刻/转移/升阶计划（拓印与祛魔见 `ops_disenchant`）。

use crate::catalog::{base_xp_value, find_enchant};
use crate::rng::RouteOffer;
use crate::types::{
    EnchantData, EnchantEntry, EnchantError, MutexGroup, TargetKind, MAX_CURSE_ENTRIES,
    MAX_IMPRINTS, MAX_REGULAR_ENTRIES,
};

pub use crate::ops_disenchant::{
    plan_cleanse, plan_extract, plan_imprint, CleansePlan, ExtractPlan, ImprintPlan,
};

/// 装备基础词条容量（工具/武器 4，护甲单件 3）。
pub const fn base_capacity(target: TargetKind) -> u8 {
    target.base_capacity()
}

/// 装备有效词条容量（含 `curse_unstable` 时 +1）。
pub fn effective_capacity(target: TargetKind, data: &EnchantData) -> u8 {
    let bonus = u8::from(data.contains("curse_unstable"));
    target.base_capacity().saturating_add(bonus)
}

/// 计算当前已知词条占用的容量总和（未知 ID 原样保留但不计入已知容量）。
pub fn used_capacity(data: &EnchantData) -> u8 {
    data.entries
        .iter()
        .filter_map(|e| find_enchant(&e.id).map(|d| d.capacity))
        .fold(0u8, u8::saturating_add)
}

/// 校验整份 [`EnchantData`] 是否满足目标、数量、容量、互斥与升序规范。
///
/// 未知词条 ID 原样保留并跳过规则检查，以保持前向兼容。
pub fn validate_state(target: TargetKind, data: &EnchantData) -> Result<(), EnchantError> {
    if data.imprints_used > MAX_IMPRINTS {
        return Err(EnchantError::ImprintLimitReached);
    }
    if data.version != crate::types::ENCH_VERSION {
        return Ok(());
    }
    if let Some(pair) = data.entries.windows(2).find(|w| w[0].id >= w[1].id) {
        return Err(EnchantError::DuplicateEntry(pair[1].id.clone()));
    }

    let mut reg_count = 0usize;
    let mut curse_count = 0usize;
    let mut seen_mutex: Vec<(MutexGroup, &str)> = Vec::new();
    for entry in &data.entries {
        let Some(def) = find_enchant(&entry.id) else {
            continue;
        };
        if !def.targets.allows(target) {
            return Err(EnchantError::IncompatibleTarget {
                id: entry.id.clone(),
            });
        }
        if entry.level == 0 || entry.level > def.max_level {
            return Err(EnchantError::InvalidLevel {
                id: entry.id.clone(),
                level: entry.level,
            });
        }
        if def.is_curse {
            curse_count += 1;
            if curse_count > MAX_CURSE_ENTRIES {
                return Err(EnchantError::EntryLimitExceeded { curse: true });
            }
        } else {
            reg_count += 1;
            if reg_count > MAX_REGULAR_ENTRIES {
                return Err(EnchantError::EntryLimitExceeded { curse: false });
            }
        }
        if let Some(group) = def.mutex {
            if let Some((_, existing)) = seen_mutex.iter().find(|(g, _)| *g == group) {
                return Err(EnchantError::MutexConflict {
                    group,
                    existing: (*existing).to_owned(),
                    incoming: entry.id.clone(),
                });
            }
            seen_mutex.push((group, &entry.id));
        }
    }

    let used = used_capacity(data);
    let limit = effective_capacity(target, data);
    if used > limit {
        return Err(EnchantError::CapacityExceeded { used, limit });
    }
    Ok(())
}

/// 铭刻费用：`(xp, 主谱系触媒件数)`。1/2/3 阶分别为 `15/35/60 xp` 与 `1/2/3` 件触媒。
pub const fn cost_inscribe(tier: u8) -> (u64, u32) {
    match tier {
        0 | 1 => (15, 1),
        2 => (35, 2),
        _ => (60, 3),
    }
}

/// 手动重调候选池费用：`(xp, 物品键, 数量)`。
pub const fn cost_reroll() -> (u64, &'static str, u32) {
    (10, "quartz", 1)
}

/// 融合台转移 1 条等级 `level` 词条的历练费用：`12 + L * 6`（另耗 `quartz × 1`）。
pub const fn cost_transfer(level: u8) -> u64 {
    12 + (level as u64) * 6
}

/// 融合台同级升阶（`L + L -> L + 1`）的历练费用：`20 + L * 15`（另耗 `quartz × 1`）。
pub const fn cost_upgrade(level: u8) -> u64 {
    20 + (level as u64) * 15
}

/// 融合台印模拓印 1 条等级 `level` 词条的历练费用：`30 + L * 15`（另耗 `blank_scroll × 1` + `quartz × 1`）。
pub const fn cost_imprint(level: u8) -> u64 {
    30 + (level as u64) * 15
}

/// 祛魔台净洗 1 条常规词条的历练返还（基础历练值的 `500‰` 向下取整）。
pub const fn refund_cleanse(level: u8) -> u64 {
    base_xp_value(level) / 2
}

/// 祛魔台净化 1 条禁忌刻痕的固定历练费用。
pub const fn cost_purify_curse() -> u64 {
    15
}

/// 祛魔台抽印 1 条常规词条为卷轴的历练费用（另耗 `blank_scroll × 1`）。
pub const fn cost_extract_scroll() -> u64 {
    12
}

/// 铭刻执行计划。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InscribePlan {
    /// 写入目标的规范化铭刻数据。
    pub result: EnchantData,
    /// 所需历练。
    pub xp_cost: u64,
    /// 所需触媒数量。
    pub catalyst_count: u32,
}

/// 校验并构建铭刻计划（用于空装备或空白卷轴）。
pub fn plan_inscribe(
    target: TargetKind,
    existing: &EnchantData,
    offer: &RouteOffer,
) -> Result<InscribePlan, EnchantError> {
    let mut result = EnchantData {
        imprints_used: existing.imprints_used.min(MAX_IMPRINTS),
        entries: offer.entries.clone(),
        ..EnchantData::default()
    };
    result.sort_entries();
    validate_state(target, &result)?;
    Ok(InscribePlan {
        result,
        xp_cost: offer.xp_cost,
        catalyst_count: offer.catalyst_count,
    })
}

/// 转移/合并计划。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TransferPlan {
    /// 合并后的目标铭刻数据（`imprints_used` 取 `max(dst, src)`）。
    pub dst_result: EnchantData,
    /// 所需历练。
    pub xp_cost: u64,
    /// 所需 `quartz` 数量。
    pub quartz_cost: u32,
}

/// 校验并构建词条转移/合并计划。若目标已含同 ID 同级且未满级词条，自动转为同级升阶。
pub fn plan_transfer(
    dst_target: TargetKind,
    dst: &EnchantData,
    src: &EnchantData,
    entry_id: &str,
) -> Result<TransferPlan, EnchantError> {
    let src_lv = src
        .level_of(entry_id)
        .ok_or_else(|| EnchantError::EntryMissing(entry_id.to_owned()))?;
    let def =
        find_enchant(entry_id).ok_or_else(|| EnchantError::UnknownEnchant(entry_id.to_owned()))?;
    let mut result = dst.clone();
    result.imprints_used = dst.imprints_used.max(src.imprints_used).min(MAX_IMPRINTS);

    let xp_cost = if let Some(entry) = result.entries.iter_mut().find(|e| e.id == entry_id) {
        if entry.level != src_lv || entry.level >= def.max_level {
            return Err(EnchantError::CannotUpgrade {
                id: entry_id.to_owned(),
            });
        }
        entry.level += 1;
        cost_upgrade(src_lv)
    } else {
        result.entries.push(EnchantEntry::new(entry_id, src_lv));
        result.sort_entries();
        cost_transfer(src_lv)
    };
    validate_state(dst_target, &result)?;
    Ok(TransferPlan {
        dst_result: result,
        xp_cost,
        quartz_cost: 1,
    })
}

/// 同级升阶计划。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UpgradePlan {
    /// 升阶后的目标铭刻数据（`imprints_used` 取双方最大值）。
    pub dst_result: EnchantData,
    /// 升阶后的词条等级。
    pub new_level: u8,
    /// 所需历练。
    pub xp_cost: u64,
}

/// 校验并构建同级升阶计划（`L + L -> L + 1`）。
pub fn plan_upgrade(
    dst_target: TargetKind,
    dst: &EnchantData,
    src: &EnchantData,
    entry_id: &str,
) -> Result<UpgradePlan, EnchantError> {
    let dst_lv = dst
        .level_of(entry_id)
        .ok_or_else(|| EnchantError::EntryMissing(entry_id.to_owned()))?;
    let src_lv = src
        .level_of(entry_id)
        .ok_or_else(|| EnchantError::EntryMissing(entry_id.to_owned()))?;
    let def =
        find_enchant(entry_id).ok_or_else(|| EnchantError::UnknownEnchant(entry_id.to_owned()))?;
    if dst_lv != src_lv || dst_lv >= def.max_level {
        return Err(EnchantError::CannotUpgrade {
            id: entry_id.to_owned(),
        });
    }
    let mut result = dst.clone();
    result.imprints_used = dst.imprints_used.max(src.imprints_used).min(MAX_IMPRINTS);
    if let Some(e) = result.entries.iter_mut().find(|e| e.id == entry_id) {
        e.level = dst_lv + 1;
    }
    validate_state(dst_target, &result)?;
    Ok(UpgradePlan {
        dst_result: result,
        new_level: dst_lv + 1,
        xp_cost: cost_upgrade(dst_lv),
    })
}
