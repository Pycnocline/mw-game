//! 工厂运行态在单机的接线：底座箱子到物流 `ChestAccess` 的适配，与掉落载荷转换。
//! 工厂状态本身由 `mw-factory-host` 持有，单机与服务端共用。

mod rehearsal;

use crate::chests::{ChestStack, Chests, SharedChest};
use crate::dropped::Dropped;
use crate::hub_store::HubStore;
use mw_logistics::client::Shared;
use mw_logistics::store::ItemStore;
use mw_logistics::Stack;
use mw_mod_logistics::site::ChestAccess;
use mw_world::{BlockAccess, BlockId, BlockPos, World};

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

/// 箱子的现量与容量，和库存信号件读的是同一个数。
pub(crate) fn chest_fill(chest: SharedChest) -> Option<(u32, u32)> {
    ChestBridge(chest).fill_level()
}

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

    fn fill_level(&self) -> Option<(u32, u32)> {
        Some(
            self.0
                .read()
                .unwrap_or_else(|e| e.into_inner())
                .fill_level(),
        )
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

fn hub_identity(pos: BlockPos) -> usize {
    // 联柜器没有自己的存储，用坐标折成一个稳定的端点身份。
    let h = (pos.x as i64).wrapping_mul(73_856_093)
        ^ (pos.y as i64).wrapping_mul(19_349_663)
        ^ (pos.z as i64).wrapping_mul(83_492_791);
    h as usize | 1
}

/// 让工厂物品管网络直接借用底座 [`Chests`] 的包装器。
pub(crate) struct ChestsAdapter<'a> {
    pub chests: &'a mut Chests,
    /// 管线取放前核对的设备授权。
    pub ports: mw_logistics::logistics_x_later::Ports,
    pub vacuum: Option<BlockId>,
    /// 控制器能接的单机熔炉。
    pub furnaces: Option<&'a mut crate::furnaces::Furnaces>,
}

impl ChestAccess for ChestsAdapter<'_> {
    fn is_device_block(&self, world: &World, pos: BlockPos) -> bool {
        self.furnaces
            .as_ref()
            .is_some_and(|f| f.is_furnace(world, pos))
    }

    fn device_endpoint(&mut self, world: &World, pos: BlockPos) -> Option<Shared<dyn ItemStore>> {
        self.furnaces.as_mut()?.device(world, pos)
    }

    fn ports(&self) -> Option<&mw_logistics::logistics_x_later::Ports> {
        Some(&self.ports)
    }
    fn is_chest_block(&self, world: &World, pos: BlockPos) -> bool {
        world.block(pos) != self.vacuum
            && (self.chests.is_chest(world, pos) || self.chests.is_hub(world, pos))
    }

    fn vacuum_chest(&mut self, world: &World, pos: BlockPos) {
        self.chests.chest_at(world, pos);
    }

    fn is_collective(&self, world: &World, pos: BlockPos) -> bool {
        self.chests.is_hub(world, pos)
    }

    fn chest_endpoint(
        &mut self,
        world: &World,
        pos: BlockPos,
    ) -> Option<(usize, Shared<dyn ItemStore>)> {
        // 吸物箱的货只通过拾取动作或玩家交互转移，不进入管网。
        if self.vacuum.is_some() && world.block(pos) == self.vacuum {
            return None;
        }
        if self.chests.is_hub(world, pos) {
            self.chests.hubs_seen.insert(pos);
            let store: Shared<dyn ItemStore> =
                std::sync::Arc::new(std::sync::RwLock::new(HubStore::new(
                    self.chests.roster.clone(),
                    pos,
                    self.chests.hub_reach(world, pos),
                )));
            return Some((hub_identity(pos), store));
        }
        let chest: SharedChest = self.chests.chest_at(world, pos)?;
        let identity = std::sync::Arc::as_ptr(&chest) as *const () as usize;
        let bridged: Shared<dyn ItemStore> =
            std::sync::Arc::new(std::sync::RwLock::new(ChestBridge(chest)));
        Some((identity, bridged))
    }

    fn chest_identity(&self, pos: BlockPos) -> Option<usize> {
        if self.chests.hubs_seen.contains(&pos) {
            return Some(hub_identity(pos));
        }
        self.chests.identity_at(pos)
    }

    fn buffer_tier(&self, block: mw_world::BlockId) -> Option<u8> {
        self.chests.buffer_tier(block)
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod hub_tests;
