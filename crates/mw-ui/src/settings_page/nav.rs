//! 设置页的网格焦点导航与手柄/键盘确认逻辑。

use super::{Cell, Entry, Outcome, SettingsPage, TABS};
use crate::keybinds::gamepad::{GridFocus, NavDir};
use crate::settings::Settings;
use crate::widgets::nav_grid;

impl SettingsPage {
    /// 相对切换设置页签并把焦点放在新页签首个控件上。
    pub fn switch_tab(&mut self, size: (f32, f32), delta: isize, s: &Settings) {
        let len = TABS.len() as isize;
        self.tab = ((self.tab as isize + delta).rem_euclid(len)) as usize;
        self.scroll = 0;
        let g = self.geo(size, s);
        self.focus = Some(GridFocus::new(g.cols, self.entries(s).len(), true));
    }

    /// 按方向移动当前页网格焦点，并自动滚动以确保焦点行在视口内。
    pub fn nav(&mut self, size: (f32, f32), dir: NavDir, s: &Settings) -> usize {
        let g = self.geo(size, s);
        let len = self.entries(s).len();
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

    /// 激活当前焦点控件：开关翻转、设备项切换、子页按钮打开子页。
    pub fn confirm_focus(&mut self, s: &mut Settings) -> Outcome {
        let Some(f) = self.focus else {
            return Outcome::None;
        };
        let entries = self.entries(s);
        match entries.get(f.index) {
            Some(Entry::Cell(Cell::Keys)) => Outcome::OpenKeys,
            Some(Entry::Cell(Cell::PadBinds)) => Outcome::OpenPadBinds,
            Some(Entry::Cell(Cell::PerfTest)) => Outcome::OpenPerf,
            Some(Entry::Cell(Cell::Field(field))) if s.upscale.locked(*field) => Outcome::None,
            Some(Entry::Cell(Cell::Field(field))) if Settings::is_toggle(*field) => {
                super::apply_toggle(*field, s);
                Outcome::Changed
            }
            Some(Entry::Device(dev)) => {
                s.output_device = dev.clone();
                self.audio_notice = None;
                Outcome::Changed
            }
            Some(Entry::Cell(Cell::Field(_))) | None => Outcome::None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::Field;

    #[test]
    fn locked_ai_options_ignore_mouse_and_keyboard() {
        let mut page = SettingsPage::default();
        let mut s = Settings::from_json(r#"{"upscale":{"method":"ai"}}"#).unwrap();
        let before = s.upscale;
        let g = page.geo((960., 720.), &s);
        for field in [Field::FrameGen, Field::Sharpness, Field::RenderScale] {
            let index = page
                .cells()
                .iter()
                .position(|c| *c == Cell::Field(field))
                .unwrap();
            let cell = page.cell_rect(&g, index).unwrap();
            assert_eq!(
                page.press(&g, (cell.x + 1., cell.y + 1.), &mut s),
                Outcome::None
            );
            assert_eq!(page.dragging, None);
            let mut focus = GridFocus::new(g.cols, page.cells().len(), true);
            focus.index = index;
            page.focus = Some(focus);
            assert_eq!(page.confirm_focus(&mut s), Outcome::None);
        }
        assert_eq!(s.upscale, before);
    }
}
