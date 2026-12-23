//! 容器作为管网端点：箱子、抽屉柜与联柜器。联柜器没有自己的存储，端点是范围内抽屉柜的合集。

use super::containers::{ChestAccess, Containers, Roster};
use mw_logistics::client::Shared;
use mw_logistics::logistics_drawers::HUB_MAX_CABINETS;
use mw_logistics::logistics_drawers_later::relay_reach;
use mw_logistics::store::{Chest, ItemStore};
use mw_logistics::Stack;
use mw_world::{coord, BlockAccess, BlockId, BlockPos, World};
use std::sync::{Arc, RwLock, RwLockWriteGuard, TryLockError};

/// 拿得到就上写锁；正被占着返回 `None`。
fn try_write(chest: &Shared<Chest>) -> Option<RwLockWriteGuard<'_, Chest>> {
    match chest.try_write() {
        Ok(c) => Some(c),
        Err(TryLockError::Poisoned(e)) => Some(e.into_inner()),
        Err(TryLockError::WouldBlock) => None,
    }
}

/// 联柜器端点：只把货放进已经装着同种物品的抽屉柜，按坐标顺序；不出货。
struct HubStore {
    roster: Roster,
    hub: BlockPos,
    reach: i32,
}

impl HubStore {
    /// 范围内的抽屉柜（三轴最大距离），按坐标顺序取前 [`HUB_MAX_CABINETS`] 个。
    fn members(&self) -> Vec<Shared<Chest>> {
        let near = |p: &BlockPos| {
            (p.x - self.hub.x)
                .abs()
                .max((p.y - self.hub.y).abs())
                .max((p.z - self.hub.z).abs())
                <= coord(self.reach)
        };
        let roster = self.roster.read().unwrap_or_else(|e| e.into_inner());
        roster
            .iter()
            .filter(|(p, _)| near(p))
            .take(HUB_MAX_CABINETS)
            .map(|(_, c)| c.clone())
            .collect()
    }
}

impl ItemStore for HubStore {
    fn give(&mut self, stack: Stack) -> u32 {
        let mut left = stack.count;
        for m in &self.members() {
            if left == 0 {
                break;
            }
            // 推送方持着源柜的写锁时源柜就在成员里：跳过它，不能再等这把锁（#2146）。
            // 管线在同一个线程里推进，占着锁的只会是这次搬运自己。
            let Some(mut c) = try_write(m) else { continue };
            if c.count_of(stack.item) > 0 {
                left -= c.give(Stack {
                    item: stack.item,
                    count: left,
                });
            }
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

impl Containers {
    /// 这一格是不是联柜器。
    pub fn is_hub(&self, world: &World, pos: BlockPos) -> bool {
        self.hub.is_some() && world.block(pos) == self.hub
    }

    pub(super) fn is_drawer_at(&self, world: &World, pos: BlockPos) -> bool {
        let block = world.block(pos);
        self.drawers.iter().any(|d| Some(d.0) == block)
    }

    /// 联柜器的端点。成员在每次放货时按名册现取，端点建好以后放的柜子也算数。
    fn hub_endpoint(&self, world: &World, hub: BlockPos) -> Shared<dyn ItemStore> {
        let reach = relay_reach([hub.x, hub.y, hub.z], |c| {
            self.relay.is_some() && world.block(BlockPos::new(c[0], c[1], c[2])) == self.relay
        });
        Arc::new(RwLock::new(HubStore {
            roster: self.roster.clone(),
            hub,
            reach,
        }))
    }
}

impl Containers {
    /// 登记一种控制器专用设备，句柄由 `open` 按坐标给出。
    pub fn set_device(&mut self, block: BlockId, open: super::containers::DeviceOpen) {
        self.device = Some((block, open));
    }
}

impl ChestAccess for Containers {
    fn is_device_block(&self, world: &World, pos: BlockPos) -> bool {
        self.device
            .as_ref()
            .is_some_and(|(block, _)| world.block(pos) == Some(*block))
    }

    fn device_endpoint(&mut self, world: &World, pos: BlockPos) -> Option<Shared<dyn ItemStore>> {
        if !self.is_device_block(world, pos) {
            return None;
        }
        self.device.as_mut().map(|(_, open)| open(pos))
    }

    fn ports(&self) -> Option<&mw_logistics::logistics_x_later::Ports> {
        Some(&self.tanks.ports)
    }
    fn buffer_tier(&self, block: BlockId) -> Option<u8> {
        self.buffers.iter().find(|b| b.0 == block).map(|b| b.1)
    }

    fn is_chest_block(&self, world: &World, pos: BlockPos) -> bool {
        (self.is_chest(world, pos) && world.block(pos) != self.vacuum) || self.is_hub(world, pos)
    }

    fn chest_endpoint(
        &mut self,
        world: &World,
        pos: BlockPos,
    ) -> Option<(usize, Shared<dyn ItemStore>)> {
        // 吸物箱只有掉落入口与手动存取。不能被缓冲箱、面件或物品管接管。
        if self.vacuum.is_some() && world.block(pos) == self.vacuum {
            return None;
        }
        if self.is_hub(world, pos) {
            self.hubs_seen.insert(pos);
            return Some((hub_identity(pos), self.hub_endpoint(world, pos)));
        }
        let chest = self.chest_at(world, pos)?;
        let identity = Arc::as_ptr(&chest) as *const () as usize;
        let store: Shared<dyn ItemStore> = chest;
        Some((identity, store))
    }

    fn is_collective(&self, world: &World, pos: BlockPos) -> bool {
        self.is_hub(world, pos)
    }

    fn chest_identity(&self, pos: BlockPos) -> Option<usize> {
        if self.hubs_seen.contains(&pos) {
            return Some(hub_identity(pos));
        }
        self.chests
            .get(&pos)
            .map(|c| Arc::as_ptr(c) as *const () as usize)
    }
}
