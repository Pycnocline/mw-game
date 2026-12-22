//! 存放类窗口的“全部存入”和“存同类”：按玩家会做的逐格 Shift 点击来做，
//! 记录和手点完全一样，单机与联机都照常翻成动作。

use mw_items::player::HOTBAR;
use mw_items::PlayerInv;

use super::{MachineModel, MachineScreen};
use crate::action::UiAction;
use crate::draw::Rect;
use crate::input::{Button, UiEvent};
use crate::slots::Region;
use crate::Data;

const WIDTH: f32 = 64.0;

/// 要存哪些。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Deposit {
    /// 主背包里未锁定的全部。
    All,
    /// 只存容器里已经有的种类。
    Matching,
}

impl MachineScreen {
    /// 标题栏里“整理”左边的两个按钮。
    pub(super) fn deposit_button(&self, which: Deposit) -> Rect {
        let sort = self.sort_button();
        let n = match which {
            Deposit::All => 1.0,
            Deposit::Matching => 2.0,
        };
        Rect::new(sort.x - n * (WIDTH + 4.0), sort.y, WIDTH, sort.h)
    }

    pub(super) fn deposit(
        &mut self,
        which: Deposit,
        data: &Data,
        player: &mut PlayerInv,
        machine: &mut dyn MachineModel,
    ) -> Vec<UiAction> {
        let pointer = self.panel.pointer;
        let slots = self.panel.slots.clone();
        let mut actions = Vec::new();
        for (r, t) in slots {
            if t.region != Region::Player || t.index < HOTBAR || player.locked.contains(&t.index) {
                continue;
            }
            let Some(stack) = player.inv.get(t.index) else {
                continue;
            };
            let kept = (0..machine.inv().len())
                .any(|i| machine.inv().get(i).is_some_and(|s| s.item == stack.item));
            if which == Deposit::Matching && !kept {
                continue;
            }
            let (x, y) = (r.x + r.w / 2.0, r.y + r.h / 2.0);
            for ev in [
                UiEvent::Move { x, y },
                UiEvent::Press {
                    button: Button::Left,
                    shift: true,
                },
                UiEvent::Release {
                    button: Button::Left,
                },
            ] {
                actions.extend(self.event(&ev, data, player, machine));
            }
        }
        let (x, y) = pointer;
        actions.extend(self.event(&UiEvent::Move { x, y }, data, player, machine));
        actions
    }
}
