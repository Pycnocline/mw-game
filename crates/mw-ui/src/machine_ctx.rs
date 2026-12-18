//! 机器界面的容器适配：把玩家背包和机器槽位接到通用的格子面板上。

use mw_items::player::{HOTBAR, PLAYER_SLOTS};
use mw_items::transfer::quick_move_within;
use mw_items::{Cursor, Inventory, ItemId, ItemRegistry, PlayerInv};

use crate::machine::{MachineModel, SlotRole};
use crate::slots::{Containers, Region, Target};

pub(crate) struct Ctx<'a> {
    pub player: &'a mut PlayerInv,
    pub machine: &'a mut dyn MachineModel,
}

impl Containers for Ctx<'_> {
    fn parts(&mut self, region: Region) -> Option<(&mut Inventory, &mut Cursor)> {
        match region {
            Region::Player => Some((&mut self.player.inv, &mut self.player.cursor)),
            Region::Machine => Some((self.machine.inv_mut(), &mut self.player.cursor)),
            _ => None,
        }
    }

    fn cursor(&mut self) -> &mut Cursor {
        &mut self.player.cursor
    }

    fn allows(&self, t: Target, item: ItemId) -> bool {
        match t.region {
            Region::Player => true,
            Region::Machine => {
                self.machine
                    .spec()
                    .slots
                    .get(t.index)
                    .is_some_and(|s| s.role != SlotRole::Output)
                    && self.machine.accepts(t.index, item)
            }
            _ => false,
        }
    }

    fn quick_move(&mut self, reg: &ItemRegistry, t: Target) {
        match t.region {
            Region::Machine => {
                if let Some(s) = self.machine.inv().get(t.index) {
                    let rest = self.player.inv.insert(reg, s);
                    self.machine.inv_mut().set(t.index, rest);
                }
            }
            Region::Player => {
                let Some(mut s) = self.player.inv.get(t.index) else {
                    return;
                };
                for i in 0..self.machine.spec().slots.len() {
                    let ok = self.allows(
                        Target {
                            region: Region::Machine,
                            index: i,
                        },
                        s.item,
                    );
                    if ok {
                        match self.machine.inv_mut().insert_into(reg, s, i..i + 1) {
                            Some(rest) => s = rest,
                            None => {
                                self.player.inv.set(t.index, None);
                                return;
                            }
                        }
                    }
                }
                self.player.inv.set(t.index, Some(s));
                let to = if t.index < HOTBAR {
                    HOTBAR..PLAYER_SLOTS
                } else {
                    0..HOTBAR
                };
                quick_move_within(reg, &mut self.player.inv, t.index, to);
            }
            _ => {}
        }
    }

    fn take_result(&mut self, _reg: &ItemRegistry, _all: bool) {}
}
