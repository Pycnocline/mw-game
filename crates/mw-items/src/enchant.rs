//! 铭刻附魔在物品层的薄接入：`ench.v1` 读写校验与玩家历练进度 [`PlayerProgress`]。

use crate::armor::ArmorSlot;
use crate::item::{ItemId, ItemRegistry, ItemStack};
use serde::{Deserialize, Serialize};

pub use mw_enchant::{
    decode_ench, encode_ench, EnchantData, EnchantEntry, EnchantError, TargetKind, ENCH_DATA_KEY,
    ENCH_VERSION,
};

/// 玩家历练与铭刻种子状态（单机与服务端共用，纯整数）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlayerProgress {
    /// 当前可消费的历练点数。
    #[serde(default)]
    pub xp: u64,
    /// 累计获得的历练总点数（仅增不减，用于成长反馈）。
    #[serde(default)]
    pub total_xp_earned: u64,
    /// 铭刻候选池推进序号；成功铭刻或付费重调时递增。
    #[serde(default)]
    pub ench_nonce: u64,
}

impl PlayerProgress {
    /// 是否为全零默认状态（存档时据此省略可选字段以保持旧档字节兼容）。
    pub const fn is_default(&self) -> bool {
        self.xp == 0 && self.total_xp_earned == 0 && self.ench_nonce == 0
    }

    /// 发放历练点数（饱和加法）。
    pub fn award_xp(&mut self, amount: u64) {
        self.xp = self.xp.saturating_add(amount);
        self.total_xp_earned = self.total_xp_earned.saturating_add(amount);
    }

    /// 扣除历练点数；余额不足时返回 `false` 且不修改余额。
    pub fn spend_xp(&mut self, cost: u64) -> bool {
        if self.xp < cost {
            return false;
        }
        self.xp -= cost;
        true
    }

    /// 推进铭刻候选池序号。
    pub fn bump_ench_nonce(&mut self) {
        self.ench_nonce = self.ench_nonce.saturating_add(1);
    }

    /// 仅用于界面成长反馈的派生等级（纯整数，无消费门槛）。
    ///
    /// 每 `50` 点累计历练升 1 级。
    pub const fn display_level(&self) -> u32 {
        (self.total_xp_earned / 50) as u32
    }
}

impl ItemRegistry {
    /// 推导物品对应的铭刻目标类别（不可铭刻的物品返回 `None`）。
    ///
    /// 注：`blank_scroll`（`max_stack == 64`）仅作为铭刻输入目标类别，
    /// 写入 `ench.v1` 前须由调用方先转为 `inscribed_scroll`（`max_stack == 1`）。
    pub fn enchant_target(&self, item: ItemId) -> Option<TargetKind> {
        let def = self.get(item);
        if def.tool.is_some() {
            return Some(TargetKind::Tool);
        }
        if let Some(armor) = def.armor {
            return Some(match armor.slot {
                ArmorSlot::Head => TargetKind::ArmorHead,
                ArmorSlot::Chest => TargetKind::ArmorChest,
                ArmorSlot::Legs => TargetKind::ArmorLegs,
                ArmorSlot::Boots => TargetKind::ArmorBoots,
            });
        }
        if matches!(def.key.as_str(), "blank_scroll" | "inscribed_scroll") {
            return Some(TargetKind::Scroll);
        }
        None
    }

    /// 判定该物品是否允许写入 `ench.v1` 附加数据（仅限 `max_stack == 1`）。
    pub fn can_enchant(&self, item: ItemId) -> bool {
        self.get(item).max_stack == 1
    }

    /// 读取物品堆上的 `ench.v1` 铭刻数据；无数据返回 `Ok(None)`。
    pub fn enchant_data(&self, stack: ItemStack) -> Result<Option<EnchantData>, EnchantError> {
        let Some(bytes) = self.entry(stack, ENCH_DATA_KEY) else {
            return Ok(None);
        };
        decode_ench(&bytes).map(Some)
    }

    /// 返回写入了 `ench.v1` 铭刻数据的新物品堆（原堆不变）。
    ///
    /// 拒绝可堆叠物品（`max_stack > 1`）以免产生堆叠碎片化；
    /// 传入 `None` 或空数据时移除 `ench.v1` 键。
    pub fn with_enchant(
        &self,
        stack: ItemStack,
        data: Option<&EnchantData>,
    ) -> Result<ItemStack, EnchantError> {
        if !self.can_enchant(stack.item) {
            return Err(EnchantError::StackableItemRejected);
        }
        let encoded = match data {
            None => None,
            Some(d) if d.is_empty() => None,
            Some(d) => Some(encode_ench(d)?),
        };
        Ok(self.with_entry(stack, ENCH_DATA_KEY, encoded))
    }
}
