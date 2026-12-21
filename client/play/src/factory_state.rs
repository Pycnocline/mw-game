//! 工厂运行态在单机的接线：底座箱子到物流 `ChestAccess` 的适配，与掉落载荷转换。
//! 工厂状态本身由 `mw-factory-host` 持有，单机与服务端共用。

use crate::chests::{ChestStack, Chests, SharedChest};
use crate::dropped::Dropped;
use mw_logistics::client::Shared;
use mw_logistics::store::ItemStore;
use mw_logistics::Stack;
use mw_mod_logistics::site::ChestAccess;
use mw_world::{BlockPos, World};

pub(crate) use mw_factory_host::FactoryState;

/// 把工厂包产出的掉落载荷转换为底座通用掉落类型。
pub(crate) fn into_base_drop(d: mw_machine::Dropped) -> Dropped {
    Dropped {
        pos: d.pos,
        items: d.items,
        fluids: d.fluids,
    }
}

/// 批量转换掉落载荷。
pub(crate) fn into_base_drops(drops: Vec<mw_machine::Dropped>) -> Vec<Dropped> {
    drops.into_iter().map(into_base_drop).collect()
}

/// 底座箱子句柄到物流 `ItemStore` 的零拷贝适配桥。
struct ChestBridge(SharedChest);

impl ItemStore for ChestBridge {
    fn give(&mut self, stack: Stack) -> u32 {
        self.0
            .write()
            .unwrap_or_else(|e| e.into_inner())
            .give(ChestStack::new(mw_items::ItemId(stack.item), stack.count))
    }

    fn take(&mut self, max: u32, filter: &dyn Fn(u32) -> bool) -> Option<Stack> {
        self.0
            .write()
            .unwrap_or_else(|e| e.into_inner())
            .take(max, filter)
            .map(|s| Stack {
                item: s.item.0,
                count: s.count,
            })
    }

    fn held(&self, item: u32) -> Option<u32> {
        Some(
            self.0
                .read()
                .unwrap_or_else(|e| e.into_inner())
                .count_of(item),
        )
    }

    fn peek(&self, filter: &dyn Fn(u32) -> bool) -> Option<Stack> {
        self.0
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .peek(filter)
            .map(|s| Stack {
                item: s.item.0,
                count: s.count,
            })
    }
}

/// 让工厂物品管网络直接借用底座 [`Chests`] 的包装器。
pub(crate) struct ChestsAdapter<'a>(pub &'a mut Chests);

impl ChestAccess for ChestsAdapter<'_> {
    fn ports(&self) -> Option<&mw_logistics::logistics_x_later::Ports> {
        Some(self.0.locks.ports())
    }
    fn is_chest_block(&self, world: &World, pos: BlockPos) -> bool {
        self.0.is_chest(world, pos)
    }

    fn chest_endpoint(
        &mut self,
        world: &World,
        pos: BlockPos,
    ) -> Option<(usize, Shared<dyn ItemStore>)> {
        let chest: SharedChest = self.0.chest_at(world, pos)?;
        let identity = std::sync::Arc::as_ptr(&chest) as *const () as usize;
        let bridged: Shared<dyn ItemStore> =
            std::sync::Arc::new(std::sync::RwLock::new(ChestBridge(chest)));
        Some((identity, bridged))
    }

    fn chest_identity(&self, pos: BlockPos) -> Option<usize> {
        self.0.identity_at(pos)
    }

    fn buffer_tier(&self, block: mw_world::BlockId) -> Option<u8> {
        self.0.buffer_tier(block)
    }
}
