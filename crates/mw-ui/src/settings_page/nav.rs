//! 设置页的网格焦点导航与手柄/键盘确认逻辑。

use super::{Cell, Outcome, SettingsPage};
use crate::keybinds::gamepad::{GridFocus, NavDir};
use crate::settings::Settings;
use crate::widgets::nav_grid;

impl SettingsPage {
    /// 按方向移动当前页网格焦点，并自动滚动以确保焦点行在视口内。
    pub fn nav(&mut self, size: (f32, f32), dir: NavDir) -> usize {
        let g = self.geo(size);
        let len = self.cells().len();
        let focus = self
            .focus
            .get_or_insert_with(|| GridFocus::new(g.cols, len, true));
        let idx = nav_grid(focus, g.cols, len, true, dir);
        let row = idx / g.cols;
        if row < self.scroll {
            self.scroll = row;
        } else if row >= self.scroll + g.visible_rows {
            self.scroll = row + 1 - g.visible_rows;
        }
        idx
    }

    /// 激活当前焦点控件：开关翻转、子页按钮打开子页。
    pub fn confirm_focus(&mut self, s: &mut Settings) -> Outcome {
        let Some(f) = self.focus else {
            return Outcome::None;
        };
        match self.cells().get(f.index).copied() {
            Some(Cell::Keys) => Outcome::OpenKeys,
            Some(Cell::PadBinds) => Outcome::OpenPadBinds,
            Some(Cell::Field(field)) if Settings::is_toggle(field) => {
                super::apply_toggle(field, s);
                Outcome::Changed
            }
            Some(Cell::Field(_)) | None => Outcome::None,
        }
    }
}
