//! 工匠戒指返料、遗物箱与装饰奖励袋。

use mw_coord::Coord;
use std::collections::BTreeSet;

use crate::inventory::Inventory;
use crate::item::ItemStack;

/// 工匠戒指 1 至 3 型的返料百分比。
pub const CRAFTER_PERCENT: [u32; 3] = [5, 10, 15];
/// 装饰奖励袋可以出的内容类别；不含任何功能性装备，不参与保底计数。
pub const DECOR_CONTENT: [&str; 4] = ["carpet", "display_frame", "tile_skin", "dye"];

/// 装饰奖励袋是否参与保底计数：不参与。
pub const DECOR_BAG_COUNTS_FOR_PITY: bool = false;

/// 工匠戒指：手工制作返还主材料，余量（不足一件的部分）保存在戒指上。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CrafterRing {
    percent: u32,
    carry: u32,
}

impl CrafterRing {
    /// 按型号 1 至 3 造一枚空戒指；型号越界返回 `None`。
    pub fn new(level: u8) -> Option<Self> {
        let percent = *CRAFTER_PERCENT.get(usize::from(level).checked_sub(1)?)?;
        Some(Self { percent, carry: 0 })
    }

    /// 戒指上保存的余量，单位为百分之一件，总小于 100。
    pub fn carry(&self) -> u32 {
        self.carry
    }

    /// 手工制作消耗了 `main_count` 件主材料，返回返还的整件数，余量留在戒指上。
    pub fn refund(&mut self, main_count: u32) -> u32 {
        let total = main_count * self.percent + self.carry;
        self.carry = total % 100;
        total / 100
    }
}

/// 遗物箱：死亡时在死亡位置生成，存入背包物品。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RelicChest {
    /// 死亡位置。
    pub pos: (Coord, Coord, Coord),
    owner: u64,
    team: BTreeSet<u64>,
    items: Vec<ItemStack>,
}

impl RelicChest {
    /// 取走死者背包里的全部物品存入新箱，背包被清空。
    pub fn collect(
        pos: (Coord, Coord, Coord),
        owner: u64,
        team: &[u64],
        inv: &mut Inventory,
    ) -> Self {
        let mut items = Vec::new();
        for i in 0..inv.len() {
            if let Some(s) = inv.get(i) {
                items.push(s);
                inv.set(i, None);
            }
        }
        Self {
            pos,
            owner,
            team: team.iter().copied().collect(),
            items,
        }
    }

    /// 只有死者或队伍成员能开。
    pub fn can_open(&self, player: u64) -> bool {
        player == self.owner || self.team.contains(&player)
    }

    /// 打开查看箱内物品；无权限返回 `None`。
    pub fn open(&self, player: u64) -> Option<&[ItemStack]> {
        self.can_open(player).then_some(self.items.as_slice())
    }

    /// 取出全部物品；无权限返回 `None`，箱内不变。
    pub fn take_all(&mut self, player: u64) -> Option<Vec<ItemStack>> {
        self.can_open(player)
            .then(|| std::mem::take(&mut self.items))
    }

    /// 遗物箱不被爆炸破坏。
    pub fn survives_explosion(&self) -> bool {
        true
    }
}
