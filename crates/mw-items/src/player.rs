use crate::inventory::Inventory;
use crate::item::{ItemRegistry, ItemStack};
use crate::sort::sort_range;
use crate::transfer::Cursor;

/// 快捷栏格数。背包前 9 格是快捷栏，其后是主背包。
pub const HOTBAR: usize = 9;
pub const PLAYER_SLOTS: usize = 36;

/// 玩家随身的物品状态：背包、指针上的物品和当前手持格。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlayerInv {
    pub inv: Inventory,
    pub cursor: Cursor,
    pub selected: usize,
    /// 不参与整理的格。
    pub locked: Vec<usize>,
}

impl Default for PlayerInv {
    fn default() -> Self {
        Self::new()
    }
}

impl PlayerInv {
    pub fn new() -> Self {
        Self {
            inv: Inventory::new(PLAYER_SLOTS),
            cursor: Cursor::default(),
            selected: 0,
            locked: Vec::new(),
        }
    }

    pub fn held(&self) -> Option<ItemStack> {
        self.inv.get(self.selected)
    }

    pub fn select(&mut self, slot: usize) {
        self.selected = slot.min(HOTBAR - 1);
    }

    /// 滚轮切换手持格，首尾相连。向下滚为正。
    pub fn scroll(&mut self, delta: i32) {
        let n = HOTBAR as i32;
        self.selected = (self.selected as i32 + delta).rem_euclid(n) as usize;
    }

    /// 捡起物品，返回放不下的部分。
    pub fn give(&mut self, reg: &ItemRegistry, stack: ItemStack) -> Option<ItemStack> {
        self.inv.insert(reg, stack)
    }

    /// 整理主背包，快捷栏不动。
    pub fn sort_main(&mut self, reg: &ItemRegistry) {
        sort_range(reg, &mut self.inv, HOTBAR..PLAYER_SLOTS, &self.locked);
    }
}
