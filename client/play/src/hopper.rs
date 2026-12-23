//! 单机的漏斗与合成器推进：规则在 `mw_mod_containers`，这里只接本地的箱子和熔炉表、
//! 对上的对接口，
//! 并按游戏时间把熔炼、搬运和收到信号的合成交错推进。

use crate::base_state::BaseState;
use mw_items::ItemStack;
use mw_mod_containers::crafter::{craft_at, CRAFTER_BLOCK};
use mw_mod_containers::dock::step_docks;
use mw_mod_containers::hopper::{port, spout, step_hoppers, HopperWorld, Port, HOPPER_PERIOD_MS};
use mw_world::{BlockAccess, BlockPos, BlockRegistry, World, WorldEvent};
use std::collections::{BTreeMap, BTreeSet};

/// 单机的容器视图，漏斗和库网的导入导出口共用。
pub(crate) struct Local<'a> {
    pub(crate) base: &'a mut BaseState,
    pub(crate) world: &'a World,
    pub(crate) registry: &'a dyn BlockRegistry,
    /// 正在搬运的时刻，不是漏斗在用时为 0。
    pub(crate) at_ms: u64,
}

/// 各搬运时刻（游戏毫秒）被信号停住的漏斗，没有停住的时刻不记。
pub(crate) type Stops = BTreeMap<u64, BTreeSet<[i32; 3]>>;

fn block_pos([x, y, z]: [i32; 3]) -> BlockPos {
    BlockPos::new(x, y, z)
}

fn name_at<'a>(world: &World, registry: &'a dyn BlockRegistry, pos: BlockPos) -> Option<&'a str> {
    Some(registry.def(world.block(pos)?)?.name.as_str())
}

impl Local<'_> {
    fn is_furnace(&self, pos: [i32; 3]) -> bool {
        self.block_name(pos).and_then(port) == Some(Port::Furnace)
    }
}

impl HopperWorld for Local<'_> {
    fn block_name(&self, pos: [i32; 3]) -> Option<&str> {
        name_at(self.world, self.registry, block_pos(pos))
    }

    fn slots(&mut self, pos: [i32; 3]) -> Option<Vec<Option<ItemStack>>> {
        if self.is_furnace(pos) {
            let shared = self.base.furnaces.furnace_at(self.world, block_pos(pos))?;
            let furnace = shared.read().ok()?;
            return Some(
                (0..crate::furnaces::FURNACE_SLOTS)
                    .map(|i| furnace.slot(i))
                    .collect(),
            );
        }
        let shared = self.base.chests.chest_at(self.world, block_pos(pos))?;
        let chest = shared.read().ok()?;
        Some(chest.slots.clone())
    }

    fn set_slots(&mut self, pos: [i32; 3], slots: Vec<Option<ItemStack>>) {
        if self.is_furnace(pos) {
            let Some(shared) = self.base.furnaces.furnace_at(self.world, block_pos(pos)) else {
                return;
            };
            if let Ok(mut furnace) = shared.write() {
                for (i, s) in slots.into_iter().enumerate() {
                    if furnace.slot(i) != s {
                        let limit = s.map_or(1, |s| self.base.items.max_stack(s.item));
                        furnace.set_slot(i, s, limit);
                    }
                }
            }
            return;
        }
        if let Some(shared) = self.base.chests.chest_at(self.world, block_pos(pos)) {
            if let Ok(mut chest) = shared.write() {
                chest.slots = slots;
            }
        }
    }

    fn allows(&self, hopper: [i32; 3], target: [i32; 3]) -> bool {
        let locks = &self.base.locks;
        let owner = locks.get(hopper).map_or(0, |a| a.owner());
        locks.allows(target, owner)
    }

    fn halted(&self, hopper: [i32; 3]) -> bool {
        let stops = self.base.hopper_stops.get(&self.at_ms);
        stops.is_some_and(|s| s.contains(&hopper))
    }
}

/// 合成器刚收到信号的时刻（游戏毫秒）和位置，按时刻升序。
pub(crate) type Pulses = Vec<(u64, [i32; 3])>;

/// 新放下的漏斗和合成器立刻建出空容器，没开过窗口也能吸料。
pub(crate) fn on_events(
    base: &mut BaseState,
    world: &World,
    registry: &dyn BlockRegistry,
    events: &[WorldEvent],
) {
    for event in events {
        let WorldEvent::BlockChanged { pos, .. } = *event else {
            continue;
        };
        let name = name_at(world, registry, pos);
        if name.and_then(spout).is_some() || name == Some(CRAFTER_BLOCK) {
            base.chests.chest_at(world, pos);
        }
    }
}

/// 把熔炉、漏斗和合成器从 `from_ms` 推进到 `to_ms`，返回是否有内容变化。
pub(crate) fn advance(
    base: &mut BaseState,
    world: &World,
    registry: &dyn BlockRegistry,
    (from_ms, to_ms): (u64, u64),
) -> bool {
    let later = base.crafter_pulses.partition_point(|p| p.0 <= to_ms);
    let pulses: Pulses = base.crafter_pulses.drain(..later).collect();
    // 没跨过周期边界的步子不扫箱子表。
    let slots = from_ms / HOPPER_PERIOD_MS + 1..=to_ms / HOPPER_PERIOD_MS;
    let hoppers: Vec<[i32; 3]> = if slots.is_empty() {
        Vec::new()
    } else {
        base.chests
            .entries()
            .keys()
            .filter(|&&p| name_at(world, registry, p).and_then(spout).is_some())
            .map(|p| [p.x, p.y, p.z])
            .collect()
    };
    // (时刻, 是合成吗, 位置)：同一时刻先搬运后合成。
    let mut due: Vec<(u64, bool, [i32; 3])> = pulses.iter().map(|&(t, p)| (t, true, p)).collect();
    let docks = base.docks.clone();
    if !hoppers.is_empty() || !docks.is_empty() {
        due.extend(slots.map(|n| (n * HOPPER_PERIOD_MS, false, [0; 3])));
    }
    due.sort_unstable();
    let (mut at, mut changed) = (from_ms, false);
    for (when, crafting, pos) in due {
        let next = when.max(at);
        changed |= base.furnaces.step(&base.items, &base.recipes, next - at);
        at = next;
        let (items, recipes) = (base.items.clone(), base.recipes.clone());
        let mut local = Local {
            base: &mut *base,
            world,
            registry,
            at_ms: when,
        };
        changed |= if crafting {
            craft_at(&mut local, pos, &items, &recipes)
        } else {
            step_hoppers(&mut local, &hoppers, &items) | step_docks(&mut local, &docks, &items)
        };
    }
    changed |= base.furnaces.step(&base.items, &base.recipes, to_ms - at);
    changed
}
