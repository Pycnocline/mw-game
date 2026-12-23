//! 载具和大环上的机器和电网：出发时内容跟着走，车上照常运转，停车放回原样，撞碎了掉出来。
//!
//! 它们和地面的机器归同一座工厂，位置是口袋坐标，见 `mw_fleet::pocket` 和
//! `mw_factory_host` 的 `aboard`。工厂不看空间里的方块，这里把载具和大环的变化报给它。
//! 大环首尾相接，格子先归到一圈以内；电缆不跨过接缝相连。
use crate::game::VoxelGame;
use crate::host::Host;
use mw_factory_host::{FactoryState, Haul};
use mw_fleet::{pocket, pocketed};
use mw_items::{ItemId, ItemStack};
use mw_mod_machine::MACHINE_ID;
use mw_space_store::SpaceKey;
use mw_world::body::home_of;
use mw_world::{BlockId, BlockPos, BlockRegistry, Body, WorldEvent, AIR};
use std::collections::{BTreeMap, BTreeSet};

type Cells = BTreeMap<BlockPos, BlockId>;

/// 哪些格子可能变过。
enum Stale {
    All,
    Cells(BTreeSet<BlockPos>),
}

/// 工厂已经知道的载具和大环方块。
#[derive(Default)]
pub(in crate::spaces) struct Works {
    /// 每种方块能不能离开地面运转，第一次用到时算。
    rides: Vec<bool>,
    known: BTreeMap<SpaceKey, Cells>,
    /// 方块可能变过、还没报给工厂的空间。读档后全部要报一遍。
    dirty: BTreeMap<SpaceKey, Stale>,
    /// 拆掉的机器里掉出来、还没处放的东西，按口袋坐标记。
    spilled: BTreeMap<BlockPos, Vec<ItemStack>>,
}

impl Works {
    /// 读档后的载具和大环，工厂还不知道它们。
    pub fn restored(keys: impl Iterator<Item = SpaceKey>) -> Self {
        Self {
            dirty: keys.map(|key| (key, Stale::All)).collect(),
            ..Self::default()
        }
    }

    /// 这个空间的方块可能变了，要整个比对。
    pub fn touch(&mut self, key: SpaceKey) {
        self.dirty.insert(key, Stale::All);
    }

    /// 只有这一格变了。大环有几万格，挖放一次不必整座比对。`cell` 要先归到一圈以内。
    pub fn touch_cell(&mut self, key: SpaceKey, cell: BlockPos) {
        let stale = self.dirty.entry(key);
        if let Stale::Cells(cells) = stale.or_insert_with(|| Stale::Cells(BTreeSet::new())) {
            cells.insert(cell);
        }
    }

    /// 有机器或电力设备的口袋。
    pub fn pockets(&self) -> impl Iterator<Item = BlockPos> + '_ {
        let cells = |(key, cells): (&SpaceKey, &'_ Cells)| {
            let key = *key;
            cells.keys().map(|c| pocket(key, *c)).collect::<Vec<_>>()
        };
        self.known.iter().flat_map(cells)
    }

    pub fn has(&self, key: SpaceKey, cell: BlockPos) -> bool {
        self.known.get(&key).is_some_and(|c| c.contains_key(&cell))
    }
}

/// 地上的哪些机器能上车。
pub(super) struct Boarding<'a>(Option<&'a FactoryState>, &'a dyn BlockRegistry);

impl Boarding<'_> {
    pub fn takes(&self, at: BlockPos, block: BlockId) -> bool {
        self.0.is_some_and(|f| f.can_board(self.1, at, block))
    }
}

pub(super) fn boarding<'a>(simulation: &'a Host, blocks: &'a dyn BlockRegistry) -> Boarding<'a> {
    Boarding(simulation.state().factory.as_ref(), blocks)
}

/// 机器里的一堆可能超过一组，拆开。
fn stacks(items: &mw_items::ItemRegistry, item: u32, mut n: u32) -> Vec<ItemStack> {
    let item = ItemId(item);
    let most = items.max_stack(item).max(1);
    let mut out = Vec::new();
    while n > 0 {
        let part = n.min(most);
        out.push(ItemStack::new(item, part));
        n -= part;
    }
    out
}

impl VoxelGame {
    /// 出发和停车前，先让工厂看过世界里已有的方块变化。
    pub(super) fn settle_works(&mut self) {
        let (registry, terrain_end) = (self.registry.as_ref(), self.terrain_end);
        self.dim.settle_for_save(registry, terrain_end);
    }

    /// 机器搬了家，里面的东西跟着搬。`turn` 是转过几个直角。
    pub(super) fn haul_works(&mut self, moves: &[(BlockPos, BlockPos)], turn: u8) {
        let hauls: Vec<Haul> = moves
            .iter()
            .map(|&(from, to)| Haul { from, to, turn })
            .collect();
        let state = self.dim.simulation.edit(MACHINE_ID);
        if let Some(factory) = state.and_then(|s| s.factory.as_mut()) {
            factory.haul(&hauls);
        }
    }

    /// 这辆载具的方块可能变了。
    pub(in crate::spaces) fn touch_works(&mut self, key: SpaceKey) {
        self.dim.spaces.works.touch(key);
    }

    /// 大环上能不能放这种机器或电力设备。
    pub(in crate::spaces) fn works_on_ring(&self, block: BlockId) -> bool {
        let factory = self.dim.simulation.state().factory.as_ref();
        factory.is_some_and(|f| f.rides(&*self.registry, block))
    }

    /// 把载具和大环上的方块变化报给工厂。
    pub(in crate::spaces) fn sync_works(&mut self) {
        if self.remote_life.is_some() {
            return;
        }
        let host = &mut self.dim.spaces;
        let works = &mut host.works;
        if works.dirty.is_empty() {
            return;
        }
        let world = self.dim.streamer.world();
        let state = self.dim.simulation.edit(MACHINE_ID);
        let Some(factory) = state.and_then(|s| s.factory.as_mut()) else {
            works.dirty.clear();
            return;
        };
        if works.rides.is_empty() {
            let ids = (0..self.registry.len() as u32).map(BlockId);
            works.rides = ids.map(|id| factory.rides(&*self.registry, id)).collect();
        }
        let mut events = Vec::new();
        for (key, stale) in std::mem::take(&mut works.dirty) {
            let vehicle = |y: &super::Yard| y.fleet.pose(key).is_some();
            let ours = host.rings.contains_key(&key) || host.yard.as_ref().is_some_and(vehicle);
            let space = host.spaces.get(key).filter(|_| ours);
            let runs = |b: &BlockId| works.rides.get(b.0 as usize) == Some(&true);
            let mut known = works.known.remove(&key).unwrap_or_default();
            let (now, cells): (Cells, BTreeSet<BlockPos>) = match stale {
                Stale::All => {
                    let now = space.map_or_else(Vec::new, |s| s.cells());
                    let now: Cells = now.into_iter().filter(|(_, b)| runs(b)).collect();
                    let cells = known.keys().chain(now.keys()).copied().collect();
                    (now, cells)
                }
                Stale::Cells(cells) => {
                    let at = |c: &BlockPos| Some((*c, space?.get(*c)));
                    let now = cells.iter().filter_map(at).filter(|(_, b)| runs(b));
                    (now.collect(), cells)
                }
            };
            for cell in cells {
                let new = now.get(&cell).copied().unwrap_or(AIR);
                let old = match new {
                    AIR => known.remove(&cell),
                    _ => known.insert(cell, new),
                };
                let old = old.unwrap_or(AIR);
                if old != new {
                    let pos = pocket(key, cell);
                    events.push(WorldEvent::BlockChanged { pos, old, new });
                }
            }
            if !known.is_empty() {
                works.known.insert(key, known);
            }
        }
        if events.is_empty() {
            return;
        }
        let drops = factory.aboard_changed(world, &events);
        let items = factory.industry.items();
        for drop in drops {
            let held = drop.items.iter().flat_map(|&(i, n)| stacks(items, i, n));
            let held: Vec<_> = held.collect();
            if !held.is_empty() {
                works.spilled.entry(drop.pos).or_default().extend(held);
            }
        }
    }

    /// 取走一处机器里掉出来的东西；停工的机器停放在那里的内容也倒出来。
    pub(super) fn take_spilled(&mut self, at: BlockPos) -> Vec<ItemStack> {
        self.sync_works();
        let mut out = self
            .dim
            .spaces
            .works
            .spilled
            .remove(&at)
            .unwrap_or_default();
        let state = self.dim.simulation.edit(MACHINE_ID);
        if let Some(factory) = state.and_then(|s| s.factory.as_mut()) {
            if let Some(drop) = factory.discard(at) {
                let items = factory.industry.items();
                out.extend(drop.items.iter().flat_map(|&(i, n)| stacks(items, i, n)));
            }
        }
        out
    }

    /// 有机器或电力设备的口袋，停工的也算。
    pub(super) fn works_pockets(&self) -> Vec<BlockPos> {
        let mut all: BTreeSet<_> = self.dim.spaces.works.pockets().collect();
        let factory = self.dim.simulation.state().factory.as_ref();
        let stowed = factory.into_iter().flat_map(|f| f.stowed());
        all.extend(stowed.filter(|at| pocketed(*at).is_some()));
        all.into_iter().collect()
    }

    /// 停工的机器已经不在车上了，例如连车一起消失：停放的内容算掉出来的。
    pub(super) fn drop_stowed(&mut self) {
        let gone = |at: &BlockPos| self.window_block(*at).is_none_or(|b| b == AIR);
        let gone: Vec<_> = self.works_pockets().into_iter().filter(gone).collect();
        for at in gone {
            let held = self.take_spilled(at);
            if !held.is_empty() {
                let spilled = &mut self.dim.spaces.works.spilled;
                spilled.entry(at).or_default().extend(held);
            }
        }
    }

    /// 这种方块上车后，流体、存电或设置会不会清空。
    pub(super) fn loses_aboard(&self, block: BlockId) -> bool {
        let factory = self.dim.simulation.state().factory.as_ref();
        let filler = matches!(self.registry.body(block), Some(Body::Fill(_)));
        !filler && factory.is_some_and(|f| f.loses(&*self.registry, block))
    }

    /// 没人来取的掉出物：连同载具或大环一起消失的机器里的东西，落在玩家脚边。
    pub(in crate::spaces) fn drop_spilled(&mut self) {
        let feet = self.player.body.pos.to_array();
        let all = std::mem::take(&mut self.dim.spaces.works.spilled);
        for stack in all.into_values().flatten() {
            let most = self.items().max_stack(stack.item);
            self.drop_item(feet, stack, most, 0.5);
        }
    }

    /// 这个口袋里有没有机器或电力设备，整机的任意一格都算。
    pub(super) fn works_at(&self, at: BlockPos) -> bool {
        let Some((key, cell)) = pocketed(at) else {
            return false;
        };
        let host = &self.dim.spaces;
        let home = host.spaces.get(key).map_or(cell, |s| {
            s.normalize(home_of(s, &*self.registry, cell).map_or(cell, |h| h.0))
        });
        host.works.has(key, home)
    }
}
