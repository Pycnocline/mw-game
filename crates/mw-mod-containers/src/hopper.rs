//! 漏斗：箱子和熔炉之间的自动搬运。单机与服务端只经 [`step_hoppers`] 走同一套规则。
//!
//! 漏斗本身是 5 格容器。每个周期先向出口指向的方块送一件，再从正上方的容器取一件；
//! 本周期刚到的那件要到下个周期才能再走，所以一件货一个周期最多走一格。
//! 宿主经 [`HopperWorld`] 提供方块、槽位与归属，本模块不读地形、不记时间。

use crate::crafter::{CRAFTER_BLOCK, CRAFTER_OUTPUT};
use crate::dock::dock;
use crate::{fuel_burn_ms, FURNACE_FUEL_SLOT, FURNACE_OUTPUT_SLOT};
use mw_items::{ItemRegistry, ItemStack};
use std::collections::BTreeMap;

mod staged;
pub use staged::{craft_stage, hopper_stage};

/// 漏斗的格数。
pub const HOPPER_SLOTS: usize = 5;
/// 两次搬运之间的游戏毫秒数。
pub const HOPPER_PERIOD_MS: u64 = 400;

/// 漏斗各朝向的方块名，顺序为北、东、南、西、下，与贴装族的变体一致。
pub const HOPPER_BLOCKS: [&str; 5] = [
    "base:hopper",
    "base:hopper_east",
    "base:hopper_south",
    "base:hopper_west",
    "base:hopper_floor",
];

/// 漏斗能对接的普通存储方块。抽屉柜、储罐等有自己的存取规则，不对接。
const STORES: [&str; 10] = [
    "base:chest",
    "base:chest_copper",
    "base:chest_iron",
    "base:chest_t1",
    "base:chest_t2",
    "base:chest_t3",
    "base:warehouse",
    "base:chest_display",
    "base:chest_blast",
    "base:chest_vacuum",
];

/// 方块作为搬运对象的种类。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Port {
    /// 任意格可取可放（箱子、漏斗和对接口）。
    Store,
    /// 熔炉：只从输出槽取；朝下送进原料槽，横着送进燃料槽。
    Furnace,
    /// 自动合成器：只从成品格取；只补进已经摆了同种物品的合成格，先补最少的。
    Crafter,
}

/// 方块名对应的搬运种类；不能对接返回 `None`。
pub fn port(name: &str) -> Option<Port> {
    if name == "base:furnace" {
        Some(Port::Furnace)
    } else if name == CRAFTER_BLOCK {
        Some(Port::Crafter)
    } else {
        let holds = STORES.contains(&name) || HOPPER_BLOCKS.contains(&name) || dock(name).is_some();
        holds.then_some(Port::Store)
    }
}

/// 漏斗出口指向的邻格偏移；不是漏斗返回 `None`。
pub fn spout(name: &str) -> Option<[i32; 3]> {
    let at = HOPPER_BLOCKS.iter().position(|n| *n == name)?;
    Some([[0, 0, -1], [1, 0, 0], [0, 0, 1], [-1, 0, 0], [0, -1, 0]][at])
}

/// 宿主提供给漏斗的世界视图。
pub trait HopperWorld {
    /// 该格的方块名；区块未加载返回 `None`。
    fn block_name(&self, pos: [i32; 3]) -> Option<&str>;
    /// 该格容器的全部槽位；没有容器返回 `None`。
    fn slots(&mut self, pos: [i32; 3]) -> Option<Vec<Option<ItemStack>>>;
    /// 写回槽位，长度与读到的相同。
    fn set_slots(&mut self, pos: [i32; 3], slots: Vec<Option<ItemStack>>);
    /// 放在 `hopper` 处的漏斗能否存取 `target` 处的容器（按容器锁判断）。
    fn allows(&self, hopper: [i32; 3], target: [i32; 3]) -> bool;
    /// 漏斗是否被信号停住，默认不停。
    fn halted(&self, _hopper: [i32; 3]) -> bool {
        false
    }
}

type Fresh = BTreeMap<([i32; 3], usize), u32>;

/// 让 `hoppers`（按给出的顺序）各搬运一个周期，返回是否搬动过东西。
pub fn step_hoppers(
    world: &mut dyn HopperWorld,
    hoppers: &[[i32; 3]],
    items: &ItemRegistry,
) -> bool {
    let mut fresh = Fresh::new();
    let mut moved = false;
    for &pos in hoppers {
        let Some(out) = world.block_name(pos).and_then(spout) else {
            continue;
        };
        if world.halted(pos) {
            continue;
        }
        let front = [pos[0] + out[0], pos[1] + out[1], pos[2] + out[2]];
        let above = [pos[0], pos[1] + 1, pos[2]];
        moved |= transfer(world, pos, (pos, front), out[1] < 0, items, &mut fresh);
        moved |= transfer(world, pos, (above, pos), true, items, &mut fresh);
    }
    moved
}

/// 从 `from` 搬一件到 `to`；`down` 表示从上往下送（决定进熔炉的哪个槽）。
fn transfer(
    world: &mut dyn HopperWorld,
    hopper: [i32; 3],
    (from, to): ([i32; 3], [i32; 3]),
    down: bool,
    items: &ItemRegistry,
    fresh: &mut Fresh,
) -> bool {
    let kind = |w: &dyn HopperWorld, p| w.block_name(p).and_then(port);
    let (Some(source), Some(target)) = (kind(world, from), kind(world, to)) else {
        return false;
    };
    if !world.allows(hopper, from) || !world.allows(hopper, to) {
        return false;
    }
    let (Some(mut a), Some(mut b)) = (world.slots(from), world.slots(to)) else {
        return false;
    };
    for i in 0..a.len() {
        let locked = match source {
            Port::Store => false,
            Port::Furnace => i != FURNACE_OUTPUT_SLOT as usize,
            Port::Crafter => i != CRAFTER_OUTPUT,
        };
        if locked {
            continue;
        }
        let Some(stack) = a[i] else { continue };
        if stack.count <= fresh.get(&(from, i)).copied().unwrap_or(0) {
            continue;
        }
        let Some(j) = room(&b, target, down, &stack, items) else {
            continue;
        };
        let count = b[j].map_or(0, |s| s.count) + 1;
        b[j] = Some(stack.with_count(count));
        a[i] = (stack.count > 1).then(|| stack.with_count(stack.count - 1));
        *fresh.entry((to, j)).or_default() += 1;
        world.set_slots(from, a);
        world.set_slots(to, b);
        return true;
    }
    false
}

/// `slots` 里能再收一件 `stack` 的格：先补同种，再用空格。`down` 只对熔炉有意义：
/// 为真进原料槽，为假进燃料槽（不是燃料就没有格）。其他自动搬运件也按这条规则放。
pub fn room(
    slots: &[Option<ItemStack>],
    kind: Port,
    down: bool,
    stack: &ItemStack,
    items: &ItemRegistry,
) -> Option<usize> {
    let fuel = FURNACE_FUEL_SLOT as usize;
    let range = match kind {
        Port::Store => 0..slots.len(),
        Port::Crafter => {
            let cap = items.max_stack(stack.item);
            let grid = slots.iter().take(CRAFTER_OUTPUT).enumerate();
            return grid
                .filter_map(|(j, s)| Some((j, (*s)?)))
                .filter(|(_, s)| s.same_kind(stack) && s.count < cap)
                .min_by_key(|(j, s)| (s.count, *j))
                .map(|(j, _)| j);
        }
        Port::Furnace if down => 0..fuel.min(slots.len()),
        Port::Furnace => {
            fuel_burn_ms(&items.get(stack.item).key)?;
            fuel..(fuel + 1).min(slots.len())
        }
    };
    let cap = items.max_stack(stack.item);
    range
        .clone()
        .find(|&j| slots[j].is_some_and(|s| s.same_kind(stack) && s.count < cap))
        .or_else(|| range.clone().find(|&j| slots[j].is_none()))
}

#[cfg(test)]
mod tests;
