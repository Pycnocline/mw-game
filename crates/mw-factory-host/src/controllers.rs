//! 工厂控制器接进工业状态：认方块、沿控制线缆找连上的容器、按工厂时钟执行、存档。
//!
//! 设置文本两种（解析在 `settings`）：`ctl:program:<固定写法 Luau>` 装程序；`ctl:name:<x>,<y>,<z>:<名字>`
//! 给一格起名，名字留空是去掉。窗口回显用同样的程序行，外加每个连上的格子一行
//! `ctl:at:<x>,<y>,<z>:<名字>`。运行逻辑在 `mw-controller`。

use crate::industry::Industry;
use crate::FactoryState;
use mw_controller::{Controller, Store};
use mw_machine::{Dropped, Factory};
use mw_mod_logistics::site::{open_device, open_store, ChestAccess, Containers};
use mw_world::{
    BlockAccess, BlockId, BlockPos, BlockRegistry, ChunkPos, World, WorldEvent, CHUNK_SIZE,
};
use std::collections::{BTreeMap, VecDeque};

mod settings;
pub(crate) use settings::Control;

/// 一个控制器最多沿多少格线缆找设备。
const MAX_CABLE: usize = 512;
/// 全部控制器每帧合用的容器操作数。
const BUDGET: u32 = 512;

struct Unit {
    controller: Controller,
    /// 连得到的容器和机器，各记相邻的那一格线缆（或控制器本身）。
    reach: BTreeMap<BlockPos, BlockPos>,
    /// 需要重新沿线缆找设备。
    stale: bool,
}

impl Unit {
    fn new(controller: Controller) -> Self {
        Self {
            controller,
            reach: BTreeMap::new(),
            stale: true,
        }
    }
}

#[derive(Default)]
pub(crate) struct Controllers {
    units: BTreeMap<BlockPos, Unit>,
    block: Option<BlockId>,
    cable: Option<BlockId>,
    /// 上次执行时的工厂时刻；读档后第一帧为 `None`，不补算进世界之前的时间。
    last_ms: Option<u64>,
    /// 宿主自己挑时机执行（见 [`FactoryState::defer_controllers`]）。
    manual: bool,
}

impl Controllers {
    pub(crate) fn bind_blocks(&mut self, registry: &dyn BlockRegistry) {
        self.block = registry.lookup("base:controller");
        self.cable = registry.lookup("base:control_cable");
    }

    /// 是不是控制器或控制线缆。
    pub(crate) fn owns(&self, id: BlockId) -> bool {
        Some(id) == self.block || Some(id) == self.cable
    }

    /// 区块载入时补登记里面没有状态的控制器（服务端首次镜像到的区块只有载入事件）。
    fn adopt(&mut self, world: &World, pos: ChunkPos) {
        let (Some(block), Some(chunk)) = (self.block, world.chunk(pos)) else {
            return;
        };
        if !chunk.palette().contains(&block) {
            return;
        }
        for (local, _) in chunk.iter().filter(|&(_, id)| id == block) {
            let at = BlockPos::new(
                pos.x * CHUNK_SIZE + i32::from(local.x),
                pos.y * CHUNK_SIZE + i32::from(local.y),
                pos.z * CHUNK_SIZE + i32::from(local.z),
            );
            self.units
                .entry(at)
                .or_insert_with(|| Unit::new(Controller::default()));
        }
    }

    pub(crate) fn has(&self, cell: BlockPos) -> bool {
        self.units.contains_key(&cell)
    }
}

fn neighbors(p: BlockPos) -> [BlockPos; 6] {
    [
        [1, 0, 0],
        [-1, 0, 0],
        [0, 1, 0],
        [0, -1, 0],
        [0, 0, 1],
        [0, 0, -1],
    ]
    .map(|d| p.offset(d))
}

impl Industry {
    /// 处理放下和拆掉、重新找设备；没有要求推迟时接着按工厂时钟执行。拆掉时返回暂存的物品。
    pub(crate) fn run_controllers<C: ChestAccess>(
        &mut self,
        world: &World,
        chests: &mut C,
        events: &[WorldEvent],
    ) -> Vec<Dropped> {
        let mut drops = Vec::new();
        let block = self.controllers.block;
        let mut changed = false;
        for event in events {
            if let WorldEvent::ChunkLoaded(chunk) = *event {
                changed = true;
                self.controllers.adopt(world, chunk);
            }
            let WorldEvent::BlockChanged { pos, old, new } = *event else {
                continue;
            };
            changed = true;
            if Some(new) == block {
                self.controllers
                    .units
                    .entry(pos)
                    .or_insert_with(|| Unit::new(Controller::default()));
            } else if Some(old) == block {
                if let Some(unit) = self.controllers.units.remove(&pos) {
                    let items = unit.controller.held().iter();
                    let items: Vec<_> = items.map(|s| (s.item, s.count)).collect();
                    if !items.is_empty() {
                        drops.push(Dropped {
                            pos,
                            items,
                            fluids: Vec::new(),
                        });
                    }
                }
            }
        }
        let cable = self.controllers.cable;
        for (&at, unit) in &mut self.controllers.units {
            unit.stale |= changed;
            if world.block(at) != block {
                continue;
            }
            let factory = &self.shop.factory;
            if std::mem::take(&mut unit.stale) {
                unit.reach = discover(world, at, cable, |p| {
                    factory.machines.machine_at(p).is_some()
                        || chests.is_chest_block(world, p)
                        || chests.is_device_block(world, p)
                });
                // 先把箱子句柄开出来，推迟执行的宿主才能在执行前填上内容。
                for (&target, &peer) in &unit.reach {
                    open(factory, chests, world, target, peer, None);
                }
            }
        }
        if !self.controllers.manual {
            self.tick_controllers(world, chests);
        }
        drops
    }

    /// 按工厂时钟推进全部控制器，在找过设备之后调用。
    pub(crate) fn tick_controllers<C: ChestAccess>(&mut self, world: &World, chests: &mut C) {
        let now = self.now_ms();
        let last = self.controllers.last_ms.replace(now).unwrap_or(now);
        let ms = u32::try_from(now.saturating_sub(last)).unwrap_or(u32::MAX);
        let count = self.items().len() as u32;
        let block = self.controllers.block;
        let mut budget = BUDGET;
        for (&at, unit) in &mut self.controllers.units {
            if world.block(at) != block {
                continue;
            }
            let factory = &self.shop.factory;
            let reach = &unit.reach;
            let mut resolve = |target: BlockPos| -> Option<Store> {
                let peer = *reach.get(&target)?;
                open(factory, chests, world, target, peer, Some(count))
            };
            unit.controller.advance(ms, &mut resolve, &mut budget);
        }
    }
}

impl FactoryState {
    /// 宿主的箱子内容要在每步中途刷新时（服务端）调用一次：之后喂事件只找设备，
    /// 执行改由 [`Self::tick_controllers`] 在刷新之后触发，否则搬运会被刷新盖掉。
    pub fn defer_controllers(&mut self) {
        self.industry.controllers.manual = true;
    }

    /// 执行控制器，配合 [`Self::defer_controllers`]。
    pub fn tick_controllers(&mut self, world: &World, containers: &mut Containers) {
        self.industry.tick_controllers(world, containers);
    }
}

/// 打开一个连上的目标：专用设备走设备句柄，其余同管线端点。
fn open<C: ChestAccess>(
    factory: &Factory,
    chests: &mut C,
    world: &World,
    target: BlockPos,
    peer: BlockPos,
    source: Option<u32>,
) -> Option<Store> {
    if chests.is_device_block(world, target) {
        return open_device(chests, world, target, peer);
    }
    open_store(factory, chests, world, target, peer, source)
}

/// 从控制器出发沿线缆广搜，返回挨着线缆或控制器的设备。
fn discover(
    world: &World,
    start: BlockPos,
    cable: Option<BlockId>,
    mut device: impl FnMut(BlockPos) -> bool,
) -> BTreeMap<BlockPos, BlockPos> {
    let mut found = BTreeMap::new();
    let mut seen = std::collections::BTreeSet::from([start]);
    let mut queue = VecDeque::from([start]);
    let mut cables = 0;
    while let Some(from) = queue.pop_front() {
        for p in neighbors(from) {
            if !seen.insert(p) {
                continue;
            }
            let here = world.block(p);
            if here.is_some() && here == cable {
                if cables < MAX_CABLE {
                    cables += 1;
                    queue.push_back(p);
                }
            } else if device(p) {
                found.insert(p, from);
            }
        }
    }
    found
}
