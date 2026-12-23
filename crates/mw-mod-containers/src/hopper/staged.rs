//! 在 [`Containers`] 上跑一个漏斗周期或一批合成，结果写成暂存差量，供服务端记日志后提交。

use super::{step_hoppers, HopperWorld, HOPPER_SLOTS};
use crate::crafter::craft_at;
use crate::dock::step_docks;
use crate::{Containers, ContainersStage, Write};
use mw_items::{ItemStack, RecipeRegistry};
use std::collections::BTreeMap;

struct Overlay<'a, N, H> {
    state: &'a Containers,
    name: N,
    halted: H,
    changed: BTreeMap<[i32; 3], Vec<Option<ItemStack>>>,
}

impl<'a, N: Fn([i32; 3]) -> Option<&'a str>, H: Fn([i32; 3]) -> bool> HopperWorld
    for Overlay<'a, N, H>
{
    fn block_name(&self, pos: [i32; 3]) -> Option<&str> {
        (self.name)(pos)
    }

    fn slots(&mut self, pos: [i32; 3]) -> Option<Vec<Option<ItemStack>>> {
        match self.changed.get(&pos) {
            Some(slots) => Some(slots.clone()),
            None => Some(self.state.get(pos)?.slots().to_vec()),
        }
    }

    fn set_slots(&mut self, pos: [i32; 3], slots: Vec<Option<ItemStack>>) {
        self.changed.insert(pos, slots);
    }

    fn allows(&self, hopper: [i32; 3], target: [i32; 3]) -> bool {
        // 没有归属记录的漏斗只能碰没上锁的容器。
        let owner = self.state.locks.get(hopper).map_or(0, |a| a.owner());
        self.state.locks.allows(target, owner)
    }

    fn halted(&self, hopper: [i32; 3]) -> bool {
        (self.halted)(hopper)
    }
}

/// 全部漏斗搬运一个周期、再让 `docks`（发货口，收货口）各送一批的差量。`name` 给出已加载格子的方块名，`halted` 给出被停住的漏斗。
pub fn hopper_stage<'a>(
    state: &'a Containers,
    name: impl Fn([i32; 3]) -> Option<&'a str>,
    halted: impl Fn([i32; 3]) -> bool,
    docks: &[([i32; 3], [i32; 3])],
) -> ContainersStage {
    let hoppers: Vec<[i32; 3]> = state
        .iter()
        .filter(|(_, c)| c.slots().len() == HOPPER_SLOTS)
        .map(|(p, _)| *p)
        .collect();
    let mut world = Overlay {
        state,
        name,
        halted,
        changed: BTreeMap::new(),
    };
    let items = state.items().clone();
    step_hoppers(&mut world, &hoppers, &items);
    step_docks(&mut world, docks, &items);
    world.finish()
}

/// `cells` 里的合成器各做一份的差量。
pub fn craft_stage<'a>(
    state: &'a Containers,
    name: impl Fn([i32; 3]) -> Option<&'a str>,
    cells: &[[i32; 3]],
    recipes: &RecipeRegistry,
) -> ContainersStage {
    let mut world = Overlay {
        state,
        name,
        halted: |_| false,
        changed: BTreeMap::new(),
    };
    let items = state.items().clone();
    for &pos in cells {
        craft_at(&mut world, pos, &items, recipes);
    }
    world.finish()
}

impl<N, H> Overlay<'_, N, H> {
    fn finish(self) -> ContainersStage {
        let mut stage = ContainersStage::default();
        for (pos, slots) in self.changed {
            let Some(chest) = self.state.get(pos) else {
                continue;
            };
            let image = slots
                .iter()
                .map(|s| s.map(|s| (chest.key_of(&s), s.count)))
                .collect();
            stage.put(pos, Write::Image(image));
        }
        stage
    }
}
