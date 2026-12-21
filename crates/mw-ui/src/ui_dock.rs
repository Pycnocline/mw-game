//! `Ui` 与常驻查询栏的衔接：摆放、换外观和查询接口；分发与叠画见 `ui_lookup.rs`。

use mw_items::{ItemId, PlayerInv};

use crate::draw::{DrawCmd, DrawList, Rect};
use crate::lookup_dock::{place, Placement};
use crate::machine::MachineModel;
use crate::ui::{Data, Screen, Ui};

impl Ui {
    /// 查询栏此刻的位置；没启用、放不下或当前界面不适合时为 `None`。
    pub fn dock_rect(&self) -> Option<Rect> {
        self.placement().map(|p| p.rect)
    }

    /// 打开的是容器类窗口或配方页：用浅灰外观。
    fn in_container(&self) -> bool {
        matches!(
            self.screen,
            Screen::Inventory(_)
                | Screen::Creative(_)
                | Screen::Machine(_)
                | Screen::Vault(_)
                | Screen::Drive(_)
                | Screen::Pattern(_)
                | Screen::Providers(_)
                | Screen::Order(_)
                | Screen::Tank(_)
                | Screen::Disposal(_)
                | Screen::Site(_)
                | Screen::Recipes(_)
        )
    }

    pub(crate) fn placement(&self) -> Option<Placement> {
        let panel = match &self.screen {
            Screen::Inventory(s) => s.panel_rect(),
            Screen::Creative(s) => s.panel_rect(),
            Screen::Machine(s) => s.panel_rect(),
            Screen::Vault(s) => s.panel_rect(),
            Screen::Drive(s) => s.panel_rect(),
            Screen::Pattern(s) => s.panel_rect(),
            Screen::Providers(s) => s.panel_rect(),
            _ => return None,
        };
        self.scope
            .recipe_panel
            .then(|| place(self.size, panel))
            .flatten()
    }

    /// 窗口为查询栏让位后画出来的内容（不含查询栏）。
    pub(crate) fn shifted_screen(
        &self,
        data: &Data,
        player: &PlayerInv,
        machine: Option<&dyn MachineModel>,
        out: &mut DrawList,
    ) {
        let mut list = DrawList {
            light: self.in_container(),
            ..DrawList::default()
        };
        self.screen_draw(data, player, machine, &mut list);
        match self.placement() {
            Some(p) if p.shift < 0.0 => out.append_shifted(list, p.shift, self.size.0),
            _ => out.cmds.append(&mut list.cmds),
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

    /// 指针正指着的物品：按画出来的图标找，任何窗口的格子都适用。
    /// 手上拿着的那一叠画在最后，取第一个命中的即可避开它。
    pub(crate) fn hovered(
        &self,
        data: &Data,
        player: &PlayerInv,
        machine: Option<&dyn MachineModel>,
    ) -> Option<ItemId> {
        let mut list = DrawList::default();
        self.shifted_screen(data, player, machine, &mut list);
        if let Some(p) = self.placement() {
            let marks = &self.settings.bookmarks;
            self.dock.draw(p, data.items, marks, &mut list);
        }
        let (x, y) = self.dock.pointer;
        list.cmds.iter().find_map(|c| match c {
            DrawCmd::Item { rect, item, .. } if rect.contains(x, y) => Some(*item),
            _ => None,
        })
    }
}
