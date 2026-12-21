//! `Ui` 与常驻查询栏的衔接：在支持的窗口旁分发事件、叠画查询栏。

use mw_items::{ItemId, PlayerInv};

use crate::action::UiAction;
use crate::draw::{DrawCmd, DrawList, Rect};
use crate::input::{Button, Key, UiEvent};
use crate::inventory_screen::fill::FillState;
use crate::lookup_dock::{place, LookupDock, Placement};
use crate::machine::MachineModel;
use crate::ui::{Data, Screen, Ui};
use crate::widgets::button;

impl Ui {
    /// 查询栏此刻的位置；没启用、放不下或当前界面不适合时为 `None`。
    pub fn dock_rect(&self) -> Option<Rect> {
        self.placement().map(|p| p.rect)
    }

    fn placement(&self) -> Option<Placement> {
        let panel = match &self.screen {
            Screen::Inventory(s) => s.panel_rect(),
            Screen::Creative(s) => s.panel_rect(),
            Screen::Machine(s) => s.panel_rect(),
            Screen::Vault(s) => s.panel_rect(),
            Screen::Drive(s) => s.panel_rect(),
            _ => return None,
        };
        self.scope
            .recipe_panel
            .then(|| place(self.size, panel))
            .flatten()
    }

    /// 窗口为查询栏让位后画出来的内容（不含查询栏）。
    fn shifted_screen(
        &self,
        data: &Data,
        player: &PlayerInv,
        machine: Option<&dyn MachineModel>,
        out: &mut DrawList,
    ) {
        match self.placement() {
            Some(p) if p.shift < 0.0 => {
                let mut list = DrawList::default();
                self.screen_draw(data, player, machine, &mut list);
                out.append_shifted(list, p.shift, self.size.0);
            }
            _ => self.screen_draw(data, player, machine, out),
        }
    }

    /// 搜索框正在接收打字：窗口层此时应把字母键当文字，而不是动作键。
    pub fn dock_typing(&self) -> bool {
        self.dock.focus && self.dock_rect().is_some()
    }

    /// 装入机器等级与流体配方；没有机器内容的宿主不用调。
    pub fn set_station_book(&mut self, book: mw_items::StationBook) {
        self.dock.book = std::rc::Rc::new(book);
    }

    /// 查询栏的状态，便于宿主预选物品。
    pub fn dock_mut(&mut self) -> &mut crate::lookup_dock::LookupDock {
        &mut self.dock
    }

    /// 背包界面里、当前配方是合成配方时画“摆进合成格”按钮。
    fn draw_fill(&self, rect: Rect, data: &Data, player: &PlayerInv, out: &mut DrawList) {
        let Screen::Inventory(s) = &self.screen else {
            return;
        };
        let Some((recipe, ..)) = self.dock.current(data, &player.inv) else {
            return;
        };
        let Some(state) = s.fill_state(player, recipe) else {
            return;
        };
        let label = match state {
            FillState::NeedsBench => "ui.lookup.fill_bench",
            _ => "ui.lookup.fill",
        };
        let b = LookupDock::fill_button(rect);
        let hover = b.contains(self.dock.pointer.0, self.dock.pointer.1);
        let ready = state == FillState::Ready;
        button(out, b, &crate::i18n::tr(label), hover, ready);
    }

    /// 指针正指着的物品：按画出来的图标找，任何窗口的格子都适用。
    /// 手上拿着的那一叠画在最后，取第一个命中的即可避开它。
    fn hovered(
        &self,
        data: &Data,
        player: &PlayerInv,
        machine: Option<&dyn MachineModel>,
    ) -> Option<ItemId> {
        let mut list = DrawList::default();
        self.draw_screen(data, player, machine, &mut list);
        let (x, y) = self.dock.pointer;
        list.cmds.iter().find_map(|c| match c {
            DrawCmd::Item { rect, item, .. } if rect.contains(x, y) => Some(*item),
            _ => None,
        })
    }

    /// `machine` 仅在机器界面打开时使用。
    pub fn event(
        &mut self,
        ev: &UiEvent,
        data: &Data,
        player: &mut PlayerInv,
        machine: Option<&mut dyn MachineModel>,
    ) -> Vec<UiAction> {
        let Some(Placement { rect, shift }) = self.placement() else {
            self.dock.focus = false;
            return self.screen_event(ev, data, player, machine);
        };
        if *ev == UiEvent::Key(Key::Recipes) && !self.dock.focus {
            if let Some(item) = self.hovered(data, player, machine.as_deref()) {
                self.dock.look_up(item);
                return vec![];
            }
        }
        let scoped = self.scope.cached_recipes(data.recipes, &self.dock.cache);
        let scoped_data = Data {
            items: data.items,
            recipes: &scoped,
        };
        let (px, py) = self.dock.pointer;
        if matches!(
            ev,
            UiEvent::Press {
                button: Button::Left,
                ..
            }
        ) && LookupDock::fill_button(rect).contains(px, py)
        {
            if let (Screen::Inventory(s), Some((recipe, ..))) = (
                &mut self.screen,
                self.dock.current(&scoped_data, &player.inv),
            ) {
                return s.fill(data, player, recipe);
            }
        }
        let marks = &mut self.settings.bookmarks;
        let before = marks.len();
        match self.dock.event(rect, ev, &scoped_data, marks) {
            Some(mut actions) => {
                if self.settings.bookmarks.len() != before {
                    actions.push(UiAction::SettingsChanged(self.settings.clone()));
                }
                actions
            }
            // 窗口画在左移后的位置上，指针坐标要换回它自己的坐标。
            None => {
                let ev = match *ev {
                    UiEvent::Move { x, y } => UiEvent::Move { x: x - shift, y },
                    other => other,
                };
                self.screen_event(&ev, data, player, machine)
            }
        }
    }

    /// 只画打开的界面，不画快捷栏和准星；支持的窗口旁再叠画查询栏。
    pub fn draw_screen(
        &self,
        data: &Data,
        player: &PlayerInv,
        machine: Option<&dyn MachineModel>,
        out: &mut DrawList,
    ) {
        self.shifted_screen(data, player, machine, out);
        if let Some(rect) = self.dock_rect() {
            let scoped = self.scope.cached_recipes(data.recipes, &self.dock.cache);
            let scoped_data = Data {
                items: data.items,
                recipes: &scoped,
            };
            let marks = &self.settings.bookmarks;
            self.dock
                .draw(rect, &scoped_data, &player.inv, marks, self.size, out);
            self.draw_fill(rect, &scoped_data, player, out);
        }
    }
}
