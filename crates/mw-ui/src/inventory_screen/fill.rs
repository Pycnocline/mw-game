//! 把一条合成配方摆进合成格。不直接改背包：按玩家会做的点选一步步操作本界面，
//! 预测与 [`crate::slot_ops`] 记录和手动点击完全一样，宿主照常翻成动作请求。

use mw_items::{ItemId, Kind, PlayerInv, Recipe};

use super::InventoryScreen;
use crate::action::UiAction;
use crate::input::{Button, UiEvent};
use crate::slots::{Region, Target};
use crate::Data;

/// 合成格在玩家状态里的行宽。
const ROW: usize = mw_items::player::GRID_ROW;

/// 一条配方此刻能不能摆进合成格。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FillState {
    Ready,
    /// 背包里材料不够，或手上还拿着东西。
    Blocked,
    /// 合成格太小，要用工作台。
    NeedsBench,
}

/// 配方各格要放什么：`(合成格号, 物品)`。放不进 `dim` 边长时返回 `None`。
fn plan(recipe: &Recipe, dim: usize) -> Option<Vec<(usize, ItemId)>> {
    let at = |x: usize, y: usize| y * ROW + x;
    match &recipe.kind {
        Kind::Shaped { w, h, cells } => (*w <= dim && *h <= dim).then(|| {
            cells
                .iter()
                .enumerate()
                .filter_map(|(i, c)| c.map(|item| (at(i % w, i / w), item)))
                .collect()
        }),
        Kind::Shapeless(items) => (items.len() <= dim * dim).then(|| {
            items
                .iter()
                .enumerate()
                .map(|(i, &item)| (at(i % dim, i / dim), item))
                .collect()
        }),
        Kind::Process { .. } => None,
    }
}

impl InventoryScreen {
    /// 非合成配方返回 `None`。
    pub(crate) fn fill_state(&self, player: &PlayerInv, recipe: &Recipe) -> Option<FillState> {
        if !recipe.is_grid() {
            return None;
        }
        if plan(recipe, self.dim).is_none() {
            return Some(FillState::NeedsBench);
        }
        let enough = recipe
            .ingredients()
            .iter()
            .all(|n| player.inv.count(n.item) + player.grid.count(n.item) >= n.count);
        Some(if enough && player.cursor.0.is_none() {
            FillState::Ready
        } else {
            FillState::Blocked
        })
    }

    /// 先把合成格里的东西 Shift 点回背包，再按配方逐格摆一件。
    pub(crate) fn fill(
        &mut self,
        data: &Data,
        player: &mut PlayerInv,
        recipe: &Recipe,
    ) -> Vec<UiAction> {
        let mut actions = Vec::new();
        if self.fill_state(player, recipe) != Some(FillState::Ready) {
            return actions;
        }
        let Some(mut wanted) = plan(recipe, self.dim) else {
            return actions;
        };
        let pointer = self.panel.pointer;
        for i in 0..player.grid.len() {
            if player.grid.get(i).is_some() {
                self.tap(data, player, (Region::Grid, i), true, &mut actions);
            }
        }
        // 背包太满退不干净时不往上叠。
        if (0..player.grid.len()).any(|i| player.grid.get(i).is_some()) {
            wanted.clear();
        }
        while let Some(&(_, item)) = wanted.first() {
            let source =
                (0..player.inv.len()).find(|&i| player.inv.get(i).is_some_and(|s| s.item == item));
            let Some(source) = source else { break };
            self.tap(data, player, (Region::Player, source), false, &mut actions);
            if player.cursor.0.is_none() {
                break;
            }
            while player.cursor.0.is_some() {
                let Some(n) = wanted.iter().position(|&(_, i)| i == item) else {
                    break;
                };
                let (cell, _) = wanted.remove(n);
                self.click(
                    data,
                    player,
                    (Region::Grid, cell),
                    Button::Right,
                    &mut actions,
                );
            }
            if player.cursor.0.is_some() {
                self.tap(data, player, (Region::Player, source), false, &mut actions);
            }
        }
        self.move_to(data, player, pointer, &mut actions);
        actions
    }

    fn move_to(
        &mut self,
        data: &Data,
        player: &mut PlayerInv,
        (x, y): (f32, f32),
        actions: &mut Vec<UiAction>,
    ) {
        actions.extend(self.event(&UiEvent::Move { x, y }, data, player));
    }

    fn tap(
        &mut self,
        data: &Data,
        player: &mut PlayerInv,
        slot: (Region, usize),
        shift: bool,
        actions: &mut Vec<UiAction>,
    ) {
        self.press_slot(data, player, slot, Button::Left, shift, actions);
    }

    fn click(
        &mut self,
        data: &Data,
        player: &mut PlayerInv,
        slot: (Region, usize),
        button: Button,
        actions: &mut Vec<UiAction>,
    ) {
        self.press_slot(data, player, slot, button, false, actions);
    }

    fn press_slot(
        &mut self,
        data: &Data,
        player: &mut PlayerInv,
        (region, index): (Region, usize),
        button: Button,
        shift: bool,
        actions: &mut Vec<UiAction>,
    ) {
        self.relayout(data.items, player);
        let target = Target { region, index };
        let Some(&(r, _)) = self.panel.slots.iter().find(|(_, t)| *t == target) else {
            return;
        };
        self.move_to(data, player, (r.x + r.w / 2.0, r.y + r.h / 2.0), actions);
        for ev in [
            UiEvent::Press { button, shift },
            UiEvent::Release { button },
        ] {
            actions.extend(self.event(&ev, data, player));
        }
    }
}
