//! 控制器眼里的单机熔炉：直接读写这座熔炉的槽位，取放规则在 `mw_mod_containers`。

use crate::furnaces::{Furnaces, SharedFurnace, FURNACE_SLOTS};
use mw_items::{ItemRegistry, ItemStack};
use mw_logistics::client::Shared;
use mw_logistics::store::ItemStore;
use mw_mod_containers::{FurnacePort, FurnaceRules, FurnaceSlots};
use mw_world::{BlockPos, World};
use std::sync::Arc;

struct Live {
    furnace: SharedFurnace,
    items: Arc<ItemRegistry>,
}

impl FurnaceSlots for Live {
    fn read(&self) -> Vec<Option<ItemStack>> {
        self.furnace.read().map_or_else(
            |_| Vec::new(),
            |f| (0..FURNACE_SLOTS).map(|i| f.slot(i)).collect(),
        )
    }

    fn write(&mut self, slot: usize, stack: Option<ItemStack>) {
        if let Ok(mut furnace) = self.furnace.write() {
            let limit = stack.map_or(1, |s| self.items.max_stack(s.item));
            furnace.set_slot(slot, stack, limit);
        }
    }
}

/// 控制器接熔炉要用的登记表。
pub(crate) type DeviceRules = Option<(Arc<ItemRegistry>, Arc<FurnaceRules>)>;

impl Furnaces {
    /// 这一格熔炉的控制器句柄；不是熔炉或没装规则时没有。
    pub(crate) fn device(&mut self, world: &World, pos: BlockPos) -> Option<Shared<dyn ItemStore>> {
        let (items, rules) = self.device_rules.clone()?;
        let furnace = self.furnace_at(world, pos)?;
        let port = FurnacePort::new(Live { furnace, items }, rules);
        Some(port.into_shared())
    }
}
