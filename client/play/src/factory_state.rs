//! 工厂运行态在单机的接线：底座箱子到物流 `ChestAccess` 的适配，与掉落载荷转换。
//! 工厂状态本身由 `mw-factory-host` 持有，单机与服务端共用。

use crate::chests::{ChestStack, Chests, SharedChest};
use crate::dropped::Dropped;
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

/// 联柜器端点：只把货放进已经装着同种物品的抽屉柜格，按坐标顺序；不出货。
struct HubStore(Vec<SharedChest>);

impl ItemStore for HubStore {
    fn give(&mut self, stack: Stack) -> u32 {
        let mut left = stack.count;
        for m in &self.0 {
            if left == 0 {
                break;
            }
            let mut c = m.write().unwrap_or_else(|e| e.into_inner());
            if c.count_of(stack.item) == 0 {
                continue;
            }
            let put = c.give(ChestStack::new(mw_items::ItemId(stack.item), left));
            left -= put;
        }
        stack.count - left
    }

    fn take(&mut self, _max: u32, _filter: &dyn Fn(u32) -> bool) -> Option<Stack> {
        None
    }

    fn peek(&self, _filter: &dyn Fn(u32) -> bool) -> Option<Stack> {
        None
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
    pub vacuum: Option<BlockId>,
}

impl ChestAccess for ChestsAdapter<'_> {
    fn ports(&self) -> Option<&mw_logistics::logistics_x_later::Ports> {
        Some(self.chests.locks.ports())
    }
    fn is_chest_block(&self, world: &World, pos: BlockPos) -> bool {
        world.block(pos) != self.vacuum
            && (self.chests.is_chest(world, pos) || self.chests.is_hub(world, pos))
    }

    fn vacuum_chest(&mut self, world: &World, pos: BlockPos) {
        self.chests.chest_at(world, pos);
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
            let store: Shared<dyn ItemStore> = std::sync::Arc::new(std::sync::RwLock::new(
                HubStore(self.chests.hub_members(world, pos)),
            ));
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
mod tests {
    use super::*;
    use mw_world::{BlockRegistry, Chunk, ChunkPos, Registry};
    use std::sync::Arc;

    #[test]
    fn vacuum_is_a_real_chest_but_not_a_pipe_endpoint() {
        let mut registry = Registry::new();
        mw_content::logistics_blocks::register_logistics_blocks(&mut registry).unwrap();
        let vacuum = registry.lookup(mw_factory_host::VACUUM_BLOCK).unwrap();
        let display = registry.lookup("base:chest_display").unwrap();
        let at = BlockPos::new(1, 2, 3);
        let other = at.offset([1, 0, 0]);
        let mut world = World::new();
        world.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::default());
        world.set_block(at, vacuum).unwrap();
        world.set_block(other, display).unwrap();
        let mut chests = Chests::new(&registry, Arc::new(crate::default_items().unwrap().0));
        let mut adapter = ChestsAdapter {
            chests: &mut chests,
            vacuum: Some(vacuum),
        };
        adapter.vacuum_chest(&world, at);
        assert!(adapter.chest_identity(at).is_some());
        assert!(!adapter.is_chest_block(&world, at));
        assert!(adapter.chest_endpoint(&world, at).is_none());
        assert!(adapter.is_chest_block(&world, other));
        let (identity, _) = adapter.chest_endpoint(&world, other).unwrap();
        world.remove_chunk(other.chunk());
        assert_eq!(adapter.chest_endpoint(&world, other).unwrap().0, identity);
    }
}

#[cfg(test)]
mod hub_tests {
    use super::*;
    use mw_world::{BlockRegistry, Chunk, ChunkPos, Registry, AIR};
    use std::sync::Arc;

    #[test]
    fn a_hub_feeds_only_cabinets_in_range_that_already_hold_the_kind() {
        let mut reg = Registry::new();
        mw_content::logistics_blocks::register_logistics_blocks(&mut reg).unwrap();
        let (items, _) = mw_content::default_items().unwrap();
        let mut chests = Chests::new(&reg, Arc::new(items));
        let mut world = World::new();
        world.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::filled(AIR));
        let (hub, holds, empty, far) = (
            BlockPos::new(1, 1, 1),
            BlockPos::new(2, 1, 1),
            BlockPos::new(3, 1, 1),
            BlockPos::new(15, 1, 1),
        );
        world.set_block(hub, reg.lookup("base:drawer_hub").unwrap());
        for p in [holds, empty, far] {
            world.set_block(p, reg.lookup("base:drawer_1").unwrap());
        }
        // 已装着物品 3 的柜子、空柜、超出 12 格的柜子（也装着物品 3）。
        for (p, n) in [(holds, 10), (far, 10)] {
            let c = chests.chest_at(&world, p).unwrap();
            c.write()
                .unwrap()
                .give(ChestStack::new(mw_items::ItemId(3), n));
        }
        chests.chest_at(&world, empty).unwrap();
        let mut a = ChestsAdapter {
            chests: &mut chests,
            vacuum: None,
        };
        assert!(a.is_chest_block(&world, hub));
        let (_, store) = a.chest_endpoint(&world, hub).unwrap();
        let put = store.write().unwrap().give(Stack {
            item: 3,
            count: 3000,
        });
        // 只有范围内且已有同种物品的那个柜子收货：2048 - 10。
        assert_eq!(put, 2038);
        let mut count = |p| {
            chests
                .chest_at(&world, p)
                .unwrap()
                .read()
                .unwrap()
                .count_of(3)
        };
        assert_eq!((count(holds), count(empty), count(far)), (2048, 0, 10));
        // 联柜器不出货。
        assert!(a_take(&mut chests, &world, hub).is_none());
    }

    #[test]
    fn a_relay_next_to_the_hub_reaches_six_cells_further() {
        let mut reg = Registry::new();
        mw_content::logistics_blocks::register_logistics_blocks(&mut reg).unwrap();
        let (items, _) = mw_content::default_items().unwrap();
        let mut chests = Chests::new(&reg, Arc::new(items));
        let mut world = World::new();
        world.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::filled(AIR));
        world.insert_chunk(ChunkPos::new(1, 0, 0), Chunk::filled(AIR));
        let (hub, relay, near, far) = (
            BlockPos::new(1, 1, 1),
            BlockPos::new(1, 2, 1),
            BlockPos::new(15, 1, 1),
            BlockPos::new(21, 1, 1),
        );
        world.set_block(hub, reg.lookup("base:drawer_hub").unwrap());
        world.set_block(relay, reg.lookup("base:drawer_hub_relay").unwrap());
        for p in [near, far] {
            world.set_block(p, reg.lookup("base:drawer_1").unwrap());
            let c = chests.chest_at(&world, p).unwrap();
            c.write()
                .unwrap()
                .give(ChestStack::new(mw_items::ItemId(3), 1));
        }
        // 手算：范围 12 + 6 = 18。x=15 距枢纽 14 够得着，x=21 距 20 够不着。
        let mut a = ChestsAdapter {
            chests: &mut chests,
            vacuum: None,
        };
        let (_, store) = a.chest_endpoint(&world, hub).unwrap();
        assert_eq!(store.write().unwrap().give(Stack { item: 3, count: 5 }), 5);
        let n = |c: &mut Chests, p| c.chest_at(&world, p).unwrap().read().unwrap().count_of(3);
        assert_eq!((n(&mut chests, near), n(&mut chests, far)), (6, 1));
    }

    fn a_take(chests: &mut Chests, world: &World, hub: BlockPos) -> Option<Stack> {
        let mut a = ChestsAdapter {
            chests,
            vacuum: None,
        };
        let (_, store) = a.chest_endpoint(world, hub).unwrap();
        let out = store.write().unwrap().take(10, &|_| true);
        out
    }
}
