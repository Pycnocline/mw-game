//! 界面数据规则：准星信息、耐久条、生物信息、配方书签与速率。

use std::collections::BTreeSet;

use crate::item::{ItemId, ItemStack};

/// 容器浮窗最多显示的物品种类数。
pub const CONTAINER_PREVIEW_KINDS: usize = 9;

/// 准星信息。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LookInfo {
    /// 名称。
    pub name: String,
    /// 挖掘需求（硬度等级），没有则为 `None`。
    pub mining_need: Option<u8>,
    /// 设备状态文字，不是设备则为 `None`。
    pub status: Option<String>,
    /// 批次进度（百分比），仅潜行时展开。
    pub batch_progress: Option<u32>,
    /// 供电情况，仅潜行时展开。
    pub power: Option<String>,
}

/// 组装准星信息：名称、挖掘需求、设备状态始终有；潜行时再展开批次进度与供电。
pub fn look_info(
    name: &str,
    mining_need: Option<u8>,
    status: Option<&str>,
    sneaking: bool,
    batch_progress: Option<u32>,
    power: Option<&str>,
) -> LookInfo {
    LookInfo {
        name: name.to_owned(),
        mining_need,
        status: status.map(str::to_owned),
        batch_progress: batch_progress.filter(|_| sneaking),
        power: power.filter(|_| sneaking).map(str::to_owned),
    }
}

/// 容器浮窗：同种物品合并数量，按首次出现的顺序取前 9 种。
pub fn container_preview(stacks: &[ItemStack]) -> Vec<(ItemId, u32)> {
    let mut kinds: Vec<(ItemId, u32)> = Vec::new();
    for s in stacks {
        match kinds.iter_mut().find(|k| k.0 == s.item) {
            Some(k) => k.1 += s.count,
            None => kinds.push((s.item, s.count)),
        }
    }
    kinds.truncate(CONTAINER_PREVIEW_KINDS);
    kinds
}

/// 耐久条。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DurabilityBar {
    /// 剩余耐久。
    pub remaining: u32,
    /// 最大耐久。
    pub max: u32,
    /// 损坏时变灰。
    pub grey: bool,
    /// 剩余改装槽。
    pub mod_slots_left: u32,
}

/// 手持工具或已穿护甲的耐久条：剩余耐久、是否变灰、剩余改装槽。
pub fn durability_bar(wear: u32, max: u32, mod_slots: u32, mods_used: u32) -> DurabilityBar {
    DurabilityBar {
        remaining: max.saturating_sub(wear),
        max,
        grey: wear >= max,
        mod_slots_left: mod_slots.saturating_sub(mods_used),
    }
}

/// 护甲值总和，显示在背包界面；损坏的护甲是否计入未给，按传入值相加。
pub fn armor_total(values: &[u32]) -> u32 {
    values.iter().sum()
}

/// 生物信息里的掉落：只显示已被发现的，保持原顺序。
pub fn visible_drops<'a>(drops: &'a [String], discovered: &BTreeSet<String>) -> Vec<&'a str> {
    drops
        .iter()
        .filter(|d| discovered.contains(*d))
        .map(String::as_str)
        .collect()
}

/// 配方书签。
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Bookmarks {
    ids: BTreeSet<String>,
}

impl Bookmarks {
    /// 切换书签，返回切换后是否已加书签。
    pub fn toggle(&mut self, recipe_id: &str) -> bool {
        if self.ids.remove(recipe_id) {
            false
        } else {
            self.ids.insert(recipe_id.to_owned());
            true
        }
    }

    /// 是否已加书签。
    pub fn has(&self, recipe_id: &str) -> bool {
        self.ids.contains(recipe_id)
    }

    /// 全部书签，按标识排序。
    pub fn list(&self) -> Vec<&str> {
        self.ids.iter().map(String::as_str).collect()
    }
}

/// 速率计算：每游戏分钟的产出件数，向下取整；耗时为 0 返回 `None`。
pub fn rate_per_minute(output: u32, time_ms: u32) -> Option<u32> {
    (time_ms > 0).then(|| (u64::from(output) * 60_000 / u64::from(time_ms)) as u32)
}
