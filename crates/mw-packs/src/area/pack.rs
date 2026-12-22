//! [`AreaHost`] 的实现：世界经 [`AreaWorld`]，物料与电池走玩家背包。

use super::AreaWorld;
use mw_items::{ItemId, ItemRegistry, ItemStack, PlayerInv};
use mw_mod_gear::host::{AreaHost, Cell, Pool};
use mw_world::BlockId;

/// 手持电池：满电池键、空电池键、容量（与电力分片一致）。
const CELLS: [(&str, &str, u64); 3] = [
    ("cell_t1", "cell_t1_empty", 2_000),
    ("cell_t2", "cell_t2_empty", 16_000),
    ("cell_t3", "cell_t3_empty", 120_000),
];

pub(super) struct Host<'a> {
    world: &'a mut dyn AreaWorld,
    inv: &'a mut PlayerInv,
    items: &'a ItemRegistry,
    charge: &'a mut u64,
    free: bool,
}

impl<'a> Host<'a> {
    pub(super) fn new(
        world: &'a mut dyn AreaWorld,
        inv: &'a mut PlayerInv,
        items: &'a ItemRegistry,
        charge: &'a mut u64,
        free: bool,
    ) -> Self {
        Self {
            world,
            inv,
            items,
            charge,
            free,
        }
    }

    /// 方块编号对应的物品。
    fn item(&self, block: u32) -> Option<ItemId> {
        let block = BlockId(block);
        self.world.placeable(block)
    }

    fn empty_slots(&self) -> usize {
        self.inv.inv.slots().iter().filter(|s| s.is_none()).count()
    }

    fn space_for(&self, item: ItemId) -> u64 {
        let max = self.items.get(item).max_stack;
        let slots = self.inv.inv.slots().iter();
        slots
            .map(|s| match s {
                None => u64::from(max),
                Some(s) if s.item == item => u64::from(max.saturating_sub(s.count)),
                Some(_) => 0,
            })
            .sum()
    }

    /// 某级电池现在能用掉几块：叠着放的要有地方放空电池。
    fn usable_cells(&self, full: ItemId, empty: ItemId) -> u64 {
        let spare = self.space_for(empty) > 0;
        let slots = self.inv.inv.slots().iter().flatten();
        slots
            .filter(|s| s.item == full)
            .map(|s| match s.count {
                1 => 1,
                n if spare => u64::from(n),
                _ => 0,
            })
            .sum()
    }
}

impl AreaHost for Host<'_> {
    fn block(&self, cell: Cell) -> Option<u32> {
        self.world.block(cell).map(|b| b.0)
    }

    fn set_block(&mut self, cell: Cell, block: u32) {
        self.world.set(cell, BlockId(block));
    }

    fn stock(&self, block: u32) -> Pool {
        let bag = match self.item(block) {
            _ if self.free => u64::from(u32::MAX),
            Some(item) => u64::from(self.inv.inv.count(item)),
            None => 0,
        };
        Pool { bag, net: 0 }
    }

    fn room(&self, block: u32) -> Pool {
        let bag = match self.item(block) {
            _ if self.free => u64::from(u32::MAX),
            Some(item) => {
                // 留一格给用空的电池。
                let kept = if self.empty_slots() > 0 {
                    u64::from(self.items.get(item).max_stack)
                } else {
                    0
                };
                self.space_for(item).saturating_sub(kept)
            }
            None => 0,
        };
        Pool { bag, net: 0 }
    }

    fn take(&mut self, block: u32, n: u64, _use_net: bool) {
        if let Some(item) = self.item(block).filter(|_| !self.free) {
            self.inv.inv.remove(item, n as u32);
        }
    }

    fn give(&mut self, block: u32, n: u64, _use_net: bool) {
        if let Some(item) = self.item(block).filter(|_| !self.free) {
            let max = u64::from(self.items.get(item).max_stack.max(1));
            let mut left = n;
            while left > 0 {
                let count = left.min(max) as u32;
                self.inv.inv.insert(self.items, ItemStack::new(item, count));
                left -= u64::from(count);
            }
        }
    }

    fn energy(&self) -> u64 {
        if self.free {
            return u64::from(u32::MAX);
        }
        let cells = CELLS.iter().filter_map(|(full, empty, units)| {
            let (full, empty) = (self.items.id(full)?, self.items.id(empty)?);
            Some(self.usable_cells(full, empty) * units)
        });
        *self.charge + cells.sum::<u64>()
    }

    fn spend_energy(&mut self, n: u64) {
        if self.free {
            return;
        }
        for (full, empty, units) in CELLS {
            let (Some(full), Some(empty)) = (self.items.id(full), self.items.id(empty)) else {
                continue;
            };
            while *self.charge < n && self.usable_cells(full, empty) > 0 {
                self.inv.inv.remove(full, 1);
                self.inv.inv.insert(self.items, ItemStack::new(empty, 1));
                *self.charge += units;
            }
        }
        *self.charge = self.charge.saturating_sub(n);
    }
}
