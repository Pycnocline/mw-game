//! 存档前的结清：让全部维度的工厂和容器先看到还没分派的方块变化，存下的世界里方块、
//! 容器与地上的东西才对得上。
//!
//! 方块事件留在世界里，下一帧照常分派给地形、画面与玩法包。工厂对同一事件处理两遍会算错，
//! 所以 [`Settled`] 记着它已经看过前几个，下一帧只交剩下的；容器按“还在不在”判断，重复无妨。

use crate::base_state::{CHESTS_ID, FURNACES_ID};
use crate::chests::Chests;
use crate::dimension::DimensionInstance;
use crate::dropped::Dropped;
use crate::game::VoxelGame;
use crate::pockets::pocketed;
use mw_world::{BlockId, BlockPos, BlockRegistry, WorldEvent};
use std::collections::BTreeMap;

/// 一个维度里存档时提前结算、下一帧要接上的部分。
#[derive(Debug, Default)]
pub(crate) struct Settled {
    /// 工厂已经看过世界待分派事件里的前几个。
    #[cfg_attr(not(feature = "factory"), allow(dead_code))]
    seen: usize,
    /// 提前洒出的流体，地上存不住，留给下一帧交给宿主。
    spilled: Vec<Dropped>,
    /// 刚上车的方块，从世界的哪格到哪个口袋：它在地上拆出来的东西跟着走，不掉在原地。
    /// 只管到这一帧结束。
    boarded: BTreeMap<BlockPos, BlockPos>,
    /// 有没处放的货留在了载具上。
    adrift: bool,
    /// 上一帧是创造模式：拆掉的东西不还物品。
    pub creative: bool,
}

impl Settled {
    /// 这些方块刚搬上载具，拆出来的东西改放进各自的口袋。
    pub fn board(&mut self, moves: impl IntoIterator<Item = (BlockPos, BlockPos)>) {
        self.boarded.extend(moves);
    }

    /// 从拆出来的东西里挑走该上车的，连同创造模式；流体带不走，留在返回值里。
    /// 载具上断开的管线里没处放的货也留在车上，等着还给玩家。
    pub fn stow(&mut self, chests: &mut Chests, mut drops: Vec<Dropped>) -> Vec<Dropped> {
        for d in &mut drops {
            let items = std::mem::take(&mut d.items);
            if let Some(&to) = self.boarded.get(&d.pos) {
                crate::pockets::stow(chests, to, items);
            } else if pocketed(d.pos).is_some() && !items.is_empty() {
                crate::pockets::set_adrift(chests, d.pos, items);
                self.adrift = true;
            } else {
                d.items = items;
            }
        }
        drops.retain(|d| !d.items.is_empty() || !d.fluids.is_empty());
        drops
    }

    /// 载具上有没有等着还给玩家的货。
    pub fn adrift(&self) -> bool {
        self.adrift
    }

    /// 这一帧的方块变化都分派完了。
    pub fn landed(&mut self) {
        self.boarded.clear();
    }

    /// 见 [`Self::adrift`]，看过就清掉。
    pub fn clear_adrift(&mut self) {
        self.adrift = false;
    }

    /// 取走提前洒出的流体。
    pub fn take_spilled(&mut self) -> Vec<Dropped> {
        std::mem::take(&mut self.spilled)
    }

    /// 这一帧还没交给工厂的事件：`(设备事件, 完整事件)`。前者是后者滤掉纯地形区块的子序列。
    #[cfg(feature = "factory")]
    pub fn unseen<'a>(
        &mut self,
        device: &'a [WorldEvent],
        all: &'a [WorldEvent],
    ) -> (&'a [WorldEvent], &'a [WorldEvent]) {
        let (seen, rest) = all.split_at(std::mem::take(&mut self.seen).min(all.len()));
        let mut skip = 0;
        for e in seen {
            skip += usize::from(device.get(skip) == Some(e));
        }
        (&device[skip..], rest)
    }
}

impl VoxelGame {
    /// 存档前让全部维度的工厂和容器停在世界现在的时刻，并结算刚改过的方块。
    pub(crate) fn settle_for_save(&mut self) {
        let (registry, terrain_end) = (self.registry.as_ref(), self.terrain_end);
        self.dim.settle_for_save(registry, terrain_end);
        for (_, inst) in self.dims.parked_mut() {
            inst.settle_for_save(registry, terrain_end);
        }
    }
}

impl DimensionInstance {
    /// 工厂必须先补齐：管线还不知道刚拆掉的箱子，箱子里的东西一旦先掉出来，
    /// 补齐时送到的货就进了没人要的旧箱子，或者从旧箱子里再取一遍。
    pub(crate) fn settle_for_save(&mut self, registry: &dyn BlockRegistry, terrain_end: u32) {
        #[cfg(feature = "factory")]
        if let Some(state) = self.simulation.edit(mw_mod_machine::MACHINE_ID) {
            state.settle_factory();
        }
        self.settle_changes(registry, terrain_end);
    }

    /// 两帧之间也可保存，例如指令把箱子换成熔炉后立即退回标题。
    /// 先容器后工厂，与每帧分派的次序相同。
    fn settle_changes(&mut self, registry: &dyn BlockRegistry, terrain_end: u32) {
        let world = self.streamer.world();
        let simulation = &mut self.simulation;
        let events = world.pending_events();
        if !events
            .iter()
            .any(|e| matches!(e, WorldEvent::BlockChanged { .. }))
        {
            return;
        }
        let mut drops = Vec::new();
        if let Some(state) = simulation.edit(CHESTS_ID) {
            drops.extend(state.base.chests.on_events(world, events));
            crate::disposal::on_events(&mut state.base.disposals, registry, events);
            crate::hopper::on_events(&mut state.base, world, registry, events);
        }
        if let Some(state) = simulation.edit(FURNACES_ID) {
            drops.extend(state.base.furnaces.on_events(world, events));
        }
        #[cfg(feature = "factory")]
        if let Some(state) = simulation.edit(mw_mod_machine::MACHINE_ID) {
            let device = device_events(world, terrain_end, events);
            let (device, all) = state.settled.unseen(&device, events);
            drops.extend(state.factory_events(world, registry, device, all));
            state.settled.seen = events.len();
        }
        #[cfg(not(feature = "factory"))]
        let _ = terrain_end;
        if drops.is_empty() {
            return;
        }
        if let Some(state) = simulation.edit(mw_mod_drops::DROPS_ID) {
            let drops = state.settled.stow(&mut state.base.chests, drops);
            let spilled = if state.settled.creative {
                crate::creative::discard_items(drops)
            } else {
                let base = &mut state.base;
                base.loose.drop_from_machines(&base.items, drops)
            };
            state.settled.spilled.extend(spilled);
        }
    }
}

/// 天然区块不含设备。重力和地形流体仍接收完整的区块事件。
pub(crate) fn device_events<'a>(
    world: &mw_world::World,
    terrain_end: u32,
    events: &'a [WorldEvent],
) -> std::borrow::Cow<'a, [WorldEvent]> {
    let natural = |b: &BlockId| b.0 < terrain_end;
    let terrain = |e: &WorldEvent| {
        matches!(e, WorldEvent::ChunkLoaded(c)
            if world.chunk(*c).is_some_and(|ch| ch.palette().iter().all(natural)))
    };
    if events.iter().any(terrain) {
        events.iter().filter(|e| !terrain(e)).copied().collect()
    } else {
        events.into()
    }
}

#[cfg(all(test, feature = "factory"))]
mod tests {
    use super::*;
    use mw_world::ChunkPos;

    #[test]
    fn the_factory_gets_only_what_it_has_not_seen() {
        let edit = |x| WorldEvent::BlockChanged {
            pos: BlockPos::new(x, 0, 0),
            old: BlockId(1),
            new: BlockId(0),
        };
        let load = |x| WorldEvent::ChunkLoaded(ChunkPos::new(x, 0, 0));
        // 1 号区块是天然的，已从设备事件里滤掉。
        let all = [load(1), edit(1), load(2), edit(1), load(1), edit(3)];
        let device = [edit(1), load(2), edit(1), edit(3)];
        for (seen, skip) in [(0, 0), (1, 0), (2, 1), (3, 2), (5, 3), (6, 4)] {
            let mut settled = Settled {
                seen,
                ..Default::default()
            };
            let rest = settled.unseen(&device, &all);
            assert_eq!(rest, (&device[skip..], &all[seen..]), "看过 {seen} 个");
            assert_eq!(settled.unseen(&device, &all), (&device[..], &all[..]));
        }
    }
}
