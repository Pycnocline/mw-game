//! 两种带格子的架子：展示架可被物流抽取，工具架只收工具与武器、右键快速取放。

use crate::inventory::Inventory;
use crate::item::{Category, ItemRegistry, ItemStack};

/// 展示架与工具架的格数。
pub const RACK_SLOTS: usize = 4;

/// 展示架：4 格容器，物品显示在架上，物流可以放入与抽取。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DisplayRack {
    inv: Inventory,
}

impl Default for DisplayRack {
    fn default() -> Self {
        Self::new()
    }
}

impl DisplayRack {
    /// 空展示架。
    pub fn new() -> Self {
        Self {
            inv: Inventory::new(RACK_SLOTS),
        }
    }

    /// 登记册里的方块标识。
    pub const KEY: &'static str = "base:display_rack";

    /// 架上各格内容，界面按此画出展示的物品。
    pub fn slots(&self) -> &[Option<ItemStack>] {
        self.inv.slots()
    }

    /// 玩家放入：先补满同种堆再占空格，返回放不下的部分。
    pub fn put(&mut self, reg: &ItemRegistry, stack: ItemStack) -> Option<ItemStack> {
        self.inv.insert(reg, stack)
    }

    /// 玩家取出指定格至多 n 件。
    pub fn take(&mut self, slot: usize, n: u32) -> Option<ItemStack> {
        if slot >= RACK_SLOTS {
            return None;
        }
        self.inv.take_from(slot, n)
    }

    /// 物流放入，规则同 [`DisplayRack::put`]。
    pub fn logistics_insert(&mut self, reg: &ItemRegistry, stack: ItemStack) -> Option<ItemStack> {
        self.inv.insert(reg, stack)
    }

    /// 物流抽取：按格序取第一格非空物品，至多 n 件，次序固定。
    pub fn logistics_extract(&mut self, n: u32) -> Option<ItemStack> {
        let slot = self.inv.slots().iter().position(Option::is_some)?;
        self.inv.take_from(slot, n)
    }
}

/// 右键一次工具架格子的结果。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RackClick {
    /// 手里的工具挂上了空格。
    Hung,
    /// 取下了架上的工具，手里原本是空的。
    Taken(ItemStack),
    /// 手里的工具与架上的互换，给出换下来的那件。
    Swapped(ItemStack),
    /// 没有变化：手里不是工具或武器，或格子与手里都是空的。
    Nothing,
}

/// 工具架：挂 4 件工具或武器，每格一件，右键快速取放；不对物流开放。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ToolRack {
    slots: [Option<ItemStack>; RACK_SLOTS],
}

impl ToolRack {
    /// 登记册里的方块标识。
    pub const KEY: &'static str = "base:tool_rack";

    /// 空工具架。
    pub fn new() -> Self {
        Self::default()
    }

    /// 架上各格内容。
    pub fn slots(&self) -> &[Option<ItemStack>; RACK_SLOTS] {
        &self.slots
    }

    /// 右键第 `slot` 格。`hand` 是主手物品，调用方按返回值更新主手：
    /// `Hung` 清空，`Taken` 与 `Swapped` 换成返回的物品。
    pub fn click(&mut self, reg: &ItemRegistry, slot: usize, hand: Option<ItemStack>) -> RackClick {
        if slot >= RACK_SLOTS {
            return RackClick::Nothing;
        }
        let hangable = hand.filter(|h| reg.get(h.item).category == Category::Tool);
        match (hangable, self.slots[slot]) {
            (Some(h), None) => {
                self.slots[slot] = Some(h.with_count(1));
                RackClick::Hung
            }
            (Some(h), Some(old)) => {
                self.slots[slot] = Some(h.with_count(1));
                RackClick::Swapped(old)
            }
            (None, Some(old)) if hand.is_none() => {
                self.slots[slot] = None;
                RackClick::Taken(old)
            }
            _ => RackClick::Nothing,
        }
    }
}
