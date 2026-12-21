//! 野外修补包与修复台。

use std::collections::BTreeMap;

use crate::tool::ToolState;

/// 野外修补包每次恢复最大耐久的百分比。
pub const REPAIR_KIT_PERCENT: u32 = 25;
/// 每把工具每游戏日最多使用修补包的次数。
pub const REPAIR_KIT_DAILY_LIMIT: u32 = 3;
/// 修复台拆下改装件时返还材料的百分比。
pub const BENCH_REFUND_PERCENT: u32 = 50;

/// 野外修补包使用失败的原因。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KitError {
    /// 这把工具今天已用满次数。
    DailyLimit,
    /// 工具没有磨损，不消耗修补包。
    NothingToRepair,
}

/// 修补包的使用台账：每把工具记录最近使用的游戏日与当日次数。
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct KitLedger {
    used: BTreeMap<u64, (u64, u32)>,
}

impl KitLedger {
    /// 全部台账条目 `(工具编号, 游戏日, 当日次数)`，按工具编号升序，存档用。
    pub fn entries(&self) -> Vec<(u64, u64, u32)> {
        self.used.iter().map(|(&t, &(d, n))| (t, d, n)).collect()
    }

    /// 由存档条目还原。
    pub fn from_entries(entries: &[(u64, u64, u32)]) -> Self {
        Self {
            used: entries.iter().map(|&(t, d, n)| (t, (d, n))).collect(),
        }
    }

    /// 今天对该工具还能用几次。
    pub fn left(&self, tool_id: u64, day: u64) -> u32 {
        match self.used.get(&tool_id) {
            Some(&(d, n)) if d == day => REPAIR_KIT_DAILY_LIMIT.saturating_sub(n),
            _ => REPAIR_KIT_DAILY_LIMIT,
        }
    }

    /// 手持使用一个修补包，恢复最大耐久的 25%（向下取整，不超过当前磨损），返回恢复量。
    /// 失败不消耗修补包也不计次数。
    pub fn use_kit(
        &mut self,
        tool_id: u64,
        day: u64,
        tool: &mut ToolState,
        max: u32,
    ) -> Result<u32, KitError> {
        if self.left(tool_id, day) == 0 {
            return Err(KitError::DailyLimit);
        }
        let restored = (max * REPAIR_KIT_PERCENT / 100).min(tool.wear);
        if restored == 0 {
            return Err(KitError::NothingToRepair);
        }
        tool.wear -= restored;
        let count = self
            .used
            .get(&tool_id)
            .filter(|e| e.0 == day)
            .map_or(0, |e| e.1);
        self.used.insert(tool_id, (day, count + 1));
        Ok(restored)
    }
}

/// 修复台拆下改装件时返还的材料数：一半，向下取整。
pub fn dismantle_refund(cost: u32) -> u32 {
    cost * BENCH_REFUND_PERCENT / 100
}

/// 修复台批量修复：按顺序给每把工具投入材料，直到材料用完，返回剩余份数。
pub fn batch_repair(tools: &mut [(ToolState, u32)], mut units: u32) -> u32 {
    for (tool, max) in tools.iter_mut() {
        units -= tool.repair(*max, units).used;
    }
    units
}
