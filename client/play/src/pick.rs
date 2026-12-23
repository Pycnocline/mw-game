//! 中键选取：对准的方块、机器或掉落物，换成对应物品拿在手里。
//!
//! 行为对齐经典沙盒：快捷栏里已有就切过去；创造模式没有就凭空拿一组；
//! 生存模式只在背包里有时才换到手上。

use crate::game::VoxelGame;
use crate::remote::RemoteCmd;
use crate::survival::{Mode, Survival};
use mw_items::player::HOTBAR;
use mw_items::{ItemId, ItemStack};
use mw_player::Hit;
use mw_world::BlockPos;

/// 创造物品栏取物按钮：垃圾格（清光标）、取满一组（覆盖光标）。
const PALETTE_TRASH: u8 = 3;
const PALETTE_FILL: u8 = 4;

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
        self.pick_detail(item).0
    }

    /// 按中键选取 `item`；生存交换时额外返回原背包格号，供联机同步。
    pub(crate) fn pick_detail(&mut self, item: ItemId) -> (Pick, Option<usize>) {
        let inv = &mut self.inv;
        if let Some(i) = (0..HOTBAR).find(|&i| inv.inv.get(i).is_some_and(|s| s.item == item)) {
            inv.select(i);
            return (Pick::Selected(i), None);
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
            return (Pick::Created(slot), None);
        }
        let from =
            (HOTBAR..inv.inv.len()).find(|&i| inv.inv.get(i).is_some_and(|s| s.item == item));
        match from {
            Some(i) => {
                let (a, b) = (inv.inv.get(i), inv.inv.get(inv.selected));
                inv.inv.set(i, b);
                inv.inv.set(inv.selected, a);
                (Pick::Swapped, Some(i))
            }
            None => (Pick::Missing, None),
        }
    }
}

impl VoxelGame {
    /// 准星对着的东西对应的物品：比目标方块近的掉落物优先，其次是流体桶与方块（整机占位格归一到主格）。
    /// 空气和没有对应物品的方块返回 `None`。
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
        if let Some((pos, _)) = crate::bucket_use::first_fluid(self, eye.map(f64::from), dir) {
            return crate::bucket_use::bucket_for(
                self,
                &self.dim.simulation.state().base.items,
                pos,
            );
        }
        let c = hit?.cell;
        let home = self.machine_home(BlockPos::new(c.x, c.y, c.z));
        let block = self.block(home)?;
        self.bindings().item_of(block)
    }

    /// 中键：选取对准的东西。同步 `player.hotbar` 并在联机模式下排入远程背包命令；
    /// 生存模式背包里没有时返回提示文字。
    pub fn pick_look(
        &mut self,
        s: &mut Survival,
        hit: Option<Hit>,
        eye: [f32; 3],
        dir: [f32; 3],
    ) -> Option<String> {
        let item = self.pick_target(hit, eye, dir)?;
        self.apply_pick(s, item)
    }

    /// 执行一次中键选取并同步快捷栏与联机命令；生存模式缺物品时返回提示文字。
    pub(crate) fn apply_pick(&mut self, s: &mut Survival, item: ItemId) -> Option<String> {
        let remote = self.remote_inv_ready();
        // 联机生存交换需要借用光标做三次点选；光标非空时跳过，避免覆盖光标上的物品。
        if remote && s.mode == Mode::Survival && s.inv.cursor.0.is_some() {
            let in_hotbar = (0..HOTBAR).any(|i| s.inv.inv.get(i).is_some_and(|st| st.item == item));
            if !in_hotbar {
                return None;
            }
        }
        let (result, from) = s.pick_detail(item);
        match result {
            Pick::Selected(slot) => {
                self.player.hotbar.select(slot);
                None
            }
            Pick::Created(slot) => {
                self.player.hotbar.select(slot);
                if remote {
                    if let Ok(slot_u16) = u16::try_from(slot) {
                        self.push_remote_use(RemoteCmd::Palette {
                            item: item.0,
                            button: PALETTE_FILL,
                        });
                        self.push_remote_use(RemoteCmd::Inv {
                            kind: 0,
                            slot: slot_u16,
                            slot2: 0,
                            button: 0,
                        });
                        self.push_remote_use(RemoteCmd::Palette {
                            item: 0,
                            button: PALETTE_TRASH,
                        });
                    }
                }
                None
            }
            Pick::Swapped => {
                if remote {
                    if let (Some(src), Ok(dst)) = (
                        from.and_then(|i| u16::try_from(i).ok()),
                        u16::try_from(s.inv.selected),
                    ) {
                        for slot in [src, dst, src] {
                            self.push_remote_use(RemoteCmd::Inv {
                                kind: 0,
                                slot,
                                slot2: 0,
                                button: 0,
                            });
                        }
                    }
                }
                None
            }
            Pick::Missing => {
                let name = crate::i18n::item_def_name(s.items.get(item));
                Some(crate::i18n::tr_args(
                    "play.pick.missing",
                    &[("name", &name)],
                ))
            }
        }
    }
}
