//! 印模拓印与祛魔解刻（净洗返还、净化禁忌、抽印成卷）纯计划校验。

use crate::catalog::find_enchant;
use crate::ops::{
    base_capacity, cost_extract_scroll, cost_imprint, cost_purify_curse, refund_cleanse,
    used_capacity,
};
use crate::types::{EnchantData, EnchantEntry, EnchantError, TargetKind, MAX_IMPRINTS};

/// 印模拓印计划。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ImprintPlan {
    /// 拓印后原装备的新数据（`imprints_used + 1`）。
    pub src_result: EnchantData,
    /// 产出的铭文卷轴数据（`imprints_used = 2`，防止经卷轴无限二次拓印）。
    pub scroll: EnchantData,
    /// 所需历练。
    pub xp_cost: u64,
}

/// 校验并构建印模拓印计划。要求 `src.imprints_used < 2`。
pub fn plan_imprint(src: &EnchantData, entry_id: &str) -> Result<ImprintPlan, EnchantError> {
    if src.imprints_used >= MAX_IMPRINTS {
        return Err(EnchantError::ImprintLimitReached);
    }
    let level = src
        .level_of(entry_id)
        .ok_or_else(|| EnchantError::EntryMissing(entry_id.to_owned()))?;
    let mut src_result = src.clone();
    src_result.imprints_used = src.imprints_used + 1;
    let scroll = EnchantData {
        imprints_used: MAX_IMPRINTS,
        entries: vec![EnchantEntry::new(entry_id, level)],
        ..EnchantData::default()
    };
    Ok(ImprintPlan {
        src_result,
        scroll,
        xp_cost: cost_imprint(level),
    })
}

/// 净洗/净化计划。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CleansePlan {
    /// 移除指定词条后的装备数据。
    pub result: EnchantData,
    /// 净洗返还的历练点（禁忌刻痕为 0）。
    pub xp_refund: u64,
    /// 净化费用（常规词条为 0，禁忌刻痕为 15）。
    pub xp_cost: u64,
}

/// 校验并构建净洗常规词条或净化禁忌刻痕计划。
///
/// 净化 `curse_unstable` 前校验 `used_capacity <= base_capacity`，防止超容非法状态。
pub fn plan_cleanse(
    target: TargetKind,
    data: &EnchantData,
    entry_id: &str,
) -> Result<CleansePlan, EnchantError> {
    let level = data
        .level_of(entry_id)
        .ok_or_else(|| EnchantError::EntryMissing(entry_id.to_owned()))?;
    if entry_id == "curse_unstable" {
        let used = used_capacity(data);
        let base_limit = base_capacity(target);
        if used > base_limit {
            return Err(EnchantError::CapacityRollback { used, base_limit });
        }
    }
    let mut result = data.clone();
    result.entries.retain(|e| e.id != entry_id);
    let curse = find_enchant(entry_id).is_some_and(|d| d.is_curse);
    Ok(CleansePlan {
        result,
        xp_refund: if curse { 0 } else { refund_cleanse(level) },
        xp_cost: if curse { cost_purify_curse() } else { 0 },
    })
}

/// 抽印成卷计划。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExtractPlan {
    /// 失去指定词条后的原装备数据。
    pub src_result: EnchantData,
    /// 抽印得到的单条铭文卷轴数据（继承 `src.imprints_used`）。
    pub scroll: EnchantData,
    /// 所需历练。
    pub xp_cost: u64,
}

/// 校验并构建抽印成卷计划（原装备失去该词条，卷轴继承源装备的 `imprints_used`）。
pub fn plan_extract(
    target: TargetKind,
    src: &EnchantData,
    entry_id: &str,
) -> Result<ExtractPlan, EnchantError> {
    let level = src
        .level_of(entry_id)
        .ok_or_else(|| EnchantError::EntryMissing(entry_id.to_owned()))?;
    if entry_id == "curse_unstable" {
        let used = used_capacity(src);
        let base_limit = base_capacity(target);
        if used > base_limit {
            return Err(EnchantError::CapacityRollback { used, base_limit });
        }
    }
    let mut src_result = src.clone();
    src_result.entries.retain(|e| e.id != entry_id);
    let scroll = EnchantData {
        imprints_used: src.imprints_used.min(MAX_IMPRINTS),
        entries: vec![EnchantEntry::new(entry_id, level)],
        ..EnchantData::default()
    };
    Ok(ExtractPlan {
        src_result,
        scroll,
        xp_cost: cost_extract_scroll(),
    })
}
