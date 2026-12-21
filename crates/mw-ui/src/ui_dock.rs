//! `Ui` 与常驻查询栏的衔接：在支持的窗口旁分发事件、叠画查询栏。

use mw_items::{ItemId, PlayerInv};

use crate::action::UiAction;
use crate::draw::{DrawCmd, DrawList, Rect};
use crate::input::{Key, UiEvent};
use crate::lookup_dock::dock_rect;
use crate::machine::MachineModel;
use crate::ui::{Data, Screen, Ui};

impl Ui {
    /// 查询栏此刻的位置；没启用、窗口太窄或当前界面不适合时为 `None`。
    pub fn dock_rect(&self) -> Option<Rect> {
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
            .then(|| dock_rect(self.size, panel))
            .flatten()
    }

    /// 搜索框正在接收打字：窗口层此时应把字母键当文字，而不是动作键。
    pub fn dock_typing(&self) -> bool {
        self.dock.focus && self.dock_rect().is_some()
    }

    /// 查询栏的状态，便于宿主预选物品。
    pub fn dock_mut(&mut self) -> &mut crate::lookup_dock::LookupDock {
        &mut self.dock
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
        let Some(rect) = self.dock_rect() else {
            self.dock.focus = false;
            return self.screen_event(ev, data, player, machine);
        };
        if *ev == UiEvent::Key(Key::Recipes) && !self.dock.focus {
            if let Some(item) = self.hovered(data, player, machine.as_deref()) {
                self.dock.look_up(item);
                return vec![];
            }
        }
        let scoped = self.scope.scoped_recipes(data.recipes);
        let scoped_data = Data {
            items: data.items,
            recipes: &scoped,
        };
        let marks = &mut self.settings.bookmarks;
        let before = marks.len();
        match self.dock.event(rect, ev, &scoped_data, marks) {
            Some(mut actions) => {
                if self.settings.bookmarks.len() != before {
                    actions.push(UiAction::SettingsChanged(self.settings.clone()));
                }
                actions
            }
            None => self.screen_event(ev, data, player, machine),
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
        self.screen_draw(data, player, machine, out);
        if let Some(rect) = self.dock_rect() {
            let scoped = self.scope.scoped_recipes(data.recipes);
            let scoped_data = Data {
                items: data.items,
                recipes: &scoped,
            };
            let marks = &self.settings.bookmarks;
            self.dock.draw(rect, &scoped_data, &player.inv, marks, out);
        }
    }
}
