//! `Ui` 与常驻查询栏的衔接：在支持的窗口旁分发事件、叠画查询栏。

use mw_items::PlayerInv;

use crate::action::UiAction;
use crate::draw::{DrawList, Rect};
use crate::input::UiEvent;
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

    /// `machine` 仅在机器界面打开时使用。
    pub fn event(
        &mut self,
        ev: &UiEvent,
        data: &Data,
        player: &mut PlayerInv,
        machine: Option<&mut dyn MachineModel>,
    ) -> Vec<UiAction> {
        if let Some(rect) = self.dock_rect() {
            let scoped = self.scope.scoped_recipes(data.recipes);
            let scoped_data = Data {
                items: data.items,
                recipes: &scoped,
            };
            if let Some(actions) = self.dock.event(rect, ev, &scoped_data) {
                return actions;
            }
        } else {
            self.dock.focus = false;
        }
        self.screen_event(ev, data, player, machine)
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
            self.dock.draw(rect, &scoped_data, &player.inv, out);
        }
    }
}
