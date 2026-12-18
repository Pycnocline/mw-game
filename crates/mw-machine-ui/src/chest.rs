//! 箱子窗口：把物流库的 `Chest` 摆成 3×9 的格子，界面操作后逐格写回。
//!
//! 每帧重新摆一次，所以窗口开着时管线对箱子的搬运也看得见。写回按格覆盖，
//! 超出箱子每格上限的部分会退还给玩家，不会丢。

use mw_items::{Inventory, ItemId, ItemStack};
use mw_logistics::store::Chest;
use mw_logistics::Stack;
use mw_ui::machine::{MachineModel, MachineSpec, SlotRole, SlotSpec};

pub const CHEST_COLS: usize = 9;

fn layout(title: &str, slots: usize) -> MachineSpec {
    let rows = slots.div_ceil(CHEST_COLS);
    MachineSpec {
        title: title.to_string(),
        height: rows as f32 * 39.0,
        slots: (0..slots)
            .map(|i| SlotSpec {
                x: (i % CHEST_COLS) as f32 * 39.0,
                y: (i / CHEST_COLS) as f32 * 39.0,
                role: SlotRole::Input,
            })
            .collect(),
        gauges: Vec::new(),
    }
}

/// 一次界面会话内借用箱子。`finish` 之前不要动箱子。
pub struct ChestAdapter<'a> {
    chest: &'a mut Chest,
    spec: MachineSpec,
    slots: Inventory,
}

impl<'a> ChestAdapter<'a> {
    pub fn new(chest: &'a mut Chest, title: &str) -> Self {
        let n = chest.slots().len();
        let mut slots = Inventory::new(n);
        for (i, s) in chest.slots().iter().enumerate() {
            slots.set(i, s.map(|s| ItemStack::new(ItemId(s.item), s.count)));
        }
        Self {
            chest,
            spec: layout(title, n),
            slots,
        }
    }

    /// 把界面里的变化写回箱子，返回箱子放不下、应退还给玩家的物品。
    pub fn finish(self) -> Vec<ItemStack> {
        let mut refund = Vec::new();
        for i in 0..self.slots.len() {
            let stack = self.slots.get(i).map(|s| Stack {
                item: s.item.0,
                count: s.count,
            });
            if let Some(left) = self.chest.set_slot(i, stack) {
                refund.push(ItemStack::new(ItemId(left.item), left.count));
            }
        }
        refund
    }
}

impl MachineModel for ChestAdapter<'_> {
    fn spec(&self) -> &MachineSpec {
        &self.spec
    }

    fn inv(&self) -> &Inventory {
        &self.slots
    }

    fn inv_mut(&mut self) -> &mut Inventory {
        &mut self.slots
    }

    fn gauge(&self, _index: usize) -> (u64, u64) {
        (0, 1)
    }

    fn sortable(&self) -> bool {
        true
    }
}
