//! 中键选取：对准的方块、机器或掉落物，换成对应物品拿在手里。
//!
//! 行为对齐经典沙盒：快捷栏里已有就切过去；创造模式没有就凭空拿一组；
//! 生存模式只在背包里有时才换到手上。

use crate::game::VoxelGame;
use crate::survival::{Mode, Survival};
use mw_items::player::HOTBAR;
use mw_items::{ItemId, ItemStack};
use mw_player::Hit;
use mw_world::BlockPos;

/// 一次选取的结果。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pick {
    /// 快捷栏里已有，切到了那一格。
    Selected(usize),
    /// 创造模式凭空放进了这一格。
    Created(usize),
    /// 生存模式把背包里的换到了当前格。
    Swapped,
    /// 生存模式背包里没有。
    Missing,
}

impl Survival<'_> {
    /// 按中键选取 `item`。
    pub fn pick(&mut self, item: ItemId) -> Pick {
        let inv = &mut self.inv;
        if let Some(i) = (0..HOTBAR).find(|&i| inv.inv.get(i).is_some_and(|s| s.item == item)) {
            inv.select(i);
            return Pick::Selected(i);
        }
        if self.mode == Mode::Creative {
            let stack = ItemStack::new(item, self.items.max_stack(item));
            // 当前格空就放当前格；否则找空格；都满了替换当前格。
            let slot = if inv.inv.get(inv.selected).is_none() {
                inv.selected
            } else {
                (0..HOTBAR)
                    .find(|&i| inv.inv.get(i).is_none())
                    .unwrap_or(inv.selected)
            };
            inv.inv.set(slot, Some(stack));
            inv.select(slot);
            return Pick::Created(slot);
        }
        let from =
            (HOTBAR..inv.inv.len()).find(|&i| inv.inv.get(i).is_some_and(|s| s.item == item));
        match from {
            Some(i) => {
                let (a, b) = (inv.inv.get(i), inv.inv.get(inv.selected));
                inv.inv.set(i, b);
                inv.inv.set(inv.selected, a);
                Pick::Swapped
            }
            None => Pick::Missing,
        }
    }
}

impl VoxelGame {
    /// 准星对着的东西对应的物品：比目标方块近的掉落物优先，其次是方块（机器、箱子也按各自物品）。
    /// 空气、液体和没有对应物品的方块返回 `None`。
    pub fn pick_target(
        &mut self,
        hit: Option<Hit>,
        eye: [f32; 3],
        dir: [f32; 3],
    ) -> Option<ItemId> {
        let reach = hit.map_or(6.0, |h| h.distance);
        if let Some(icon) = self.look_drop(eye, dir, reach, false).and_then(|i| i.icon) {
            return Some(ItemId(icon));
        }
        // 视线先碰到流体（比目标方块近）：取对应的桶。
        if let Some((pos, _)) = crate::bucket_use::first_fluid(self, eye, dir) {
            return crate::bucket_use::bucket_for(
                self,
                &self.dim.simulation.state().base.items,
                pos,
            );
        }
        let c = hit?.cell;
        let block = self.block(BlockPos::new(c.x, c.y, c.z))?;
        self.bindings().item_of(block)
    }

    /// 中键：选取对准的东西。生存模式背包里没有时返回提示文字。
    pub fn pick_look(
        &mut self,
        s: &mut Survival,
        hit: Option<Hit>,
        eye: [f32; 3],
        dir: [f32; 3],
    ) -> Option<String> {
        let item = self.pick_target(hit, eye, dir)?;
        match s.pick(item) {
            Pick::Missing => {
                let name = crate::i18n::item_def_name(s.items.get(item));
                Some(crate::i18n::tr_args(
                    "play.pick.missing",
                    &[("name", &name)],
                ))
            }
            _ => None,
        }
    }
}
