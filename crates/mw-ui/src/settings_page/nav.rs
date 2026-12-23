//! 设置页的网格焦点导航与手柄/键盘确认逻辑。

use super::layout::Geometry;
use super::{apply_toggle, Cell, Entry, Outcome, SettingsPage, TABS};
use crate::draw::Rect;
use crate::keybinds::gamepad::{GridFocus, NavDir};
use crate::settings::Settings;
use crate::ui_audio::UiSound;
use crate::widgets::nav_grid;

impl SettingsPage {
    pub(super) fn press(&mut self, g: &Geometry, at: (f32, f32), s: &mut Settings) -> Outcome {
        self.focus = None;
        if g.done.contains(at.0, at.1) {
            self.sounds.push(UiSound::Back);
            return Outcome::Done;
        }
        if let Some(i) = g.tabs.iter().position(|r| r.contains(at.0, at.1)) {
            if self.tab != i {
                self.tab = i;
                self.scroll = 0;
                self.sounds.push(UiSound::Tab);
            }
            return Outcome::None;
        }
        let entries = self.entries(s);
        let count = entries.len();
        if let Some(t) = self
            .track(g, count)
            .filter(|t| Rect::new(t.x - 4.0, t.y, t.w + 8.0, t.h).contains(at.0, at.1))
        {
            self.bar_drag = true;
            self.drag_to(g, count, at.1, t);
            return Outcome::None;
        }
        let hit =
            (0..count).find(|&i| self.cell_rect(g, i).is_some_and(|r| r.contains(at.0, at.1)));
        match hit.map(|i| &entries[i]) {
            Some(Entry::Cell(Cell::Keys)) => {
                self.sounds.push(UiSound::Click);
                Outcome::OpenKeys
            }
            Some(Entry::Cell(Cell::PadBinds)) => {
                self.sounds.push(UiSound::Click);
                Outcome::OpenPadBinds
            }
            Some(Entry::Cell(Cell::PerfTest)) => {
                self.sounds.push(UiSound::Click);
                Outcome::OpenPerf
            }
            Some(Entry::Cell(Cell::Field(f))) if s.upscale.locked(*f) => {
                self.sounds.push(UiSound::Denied);
                Outcome::None
            }
            Some(Entry::Cell(Cell::Field(f))) if Settings::is_toggle(*f) => {
                apply_toggle(*f, s);
                self.sounds.push(UiSound::Toggle(s.fraction(*f) >= 0.5));
                Outcome::Changed
            }
            Some(Entry::Cell(Cell::Field(f))) => {
                let f = *f;
                self.dragging = Some(f);
                self.slider_bucket = None;
                self.apply_slider(g, f, at.0, s);
                Outcome::Changed
            }
            Some(Entry::Device(dev)) => {
                s.output_device = dev.clone();
                self.audio_notice = None;
                self.sounds.push(UiSound::Click);
                Outcome::Changed
            }
            None => Outcome::None,
        }
    }

    /// 相对切换设置页签并把焦点放在新页签首个控件上。
    pub fn switch_tab(&mut self, size: (f32, f32), delta: isize, s: &Settings) {
        let len = TABS.len() as isize;
        let next = ((self.tab as isize + delta).rem_euclid(len)) as usize;
        if next != self.tab {
            self.tab = next;
            self.sounds.push(UiSound::Tab);
        }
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
            Some(Entry::Cell(Cell::Keys)) => {
                self.sounds.push(UiSound::Click);
                Outcome::OpenKeys
            }
            Some(Entry::Cell(Cell::PadBinds)) => {
                self.sounds.push(UiSound::Click);
                Outcome::OpenPadBinds
            }
            Some(Entry::Cell(Cell::PerfTest)) => {
                self.sounds.push(UiSound::Click);
                Outcome::OpenPerf
            }
            Some(Entry::Cell(Cell::Field(field))) if s.upscale.locked(*field) => {
                self.sounds.push(UiSound::Denied);
                Outcome::None
            }
            Some(Entry::Cell(Cell::Field(field))) if Settings::is_toggle(*field) => {
                super::apply_toggle(*field, s);
                self.sounds.push(UiSound::Toggle(s.fraction(*field) >= 0.5));
                Outcome::Changed
            }
            Some(Entry::Device(dev)) => {
                s.output_device = dev.clone();
                self.audio_notice = None;
                self.sounds.push(UiSound::Click);
                Outcome::Changed
            }
            Some(Entry::Cell(Cell::Field(_))) | None => Outcome::None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input::UiEvent;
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
        assert_eq!(
            page.take_sounds(),
            vec![crate::ui_audio::UiSound::Denied; 6]
        );
    }

    #[test]
    fn slider_ticks_only_across_percent_buckets_and_release_is_silent() {
        let mut page = SettingsPage::default();
        let mut s = Settings::default();
        let size = (960.0, 720.0);
        let g = page.geo(size, &s);
        let idx = page
            .cells()
            .iter()
            .position(|c| *c == Cell::Field(Field::Fov))
            .unwrap();
        let r = page.cell_rect(&g, idx).unwrap();
        let bar = SettingsPage::slider(r);
        let y = bar.y + bar.h / 2.0;

        // 按下触发一次 Tick。
        page.event(
            size,
            (bar.x, y),
            &UiEvent::Press {
                button: crate::input::Button::Left,
                shift: false,
            },
            &mut s,
        );
        assert_eq!(page.take_sounds(), vec![UiSound::Tick]);

        // 同一百分比桶内微移不应再发声。
        page.event(
            size,
            (bar.x + 0.2, y),
            &UiEvent::Move { x: bar.x + 0.2, y },
            &mut s,
        );
        assert!(page.take_sounds().is_empty());

        // 拖动跨桶发一次 Tick。
        page.event(
            size,
            (bar.right(), y),
            &UiEvent::Move { x: bar.right(), y },
            &mut s,
        );
        assert_eq!(page.take_sounds(), vec![UiSound::Tick]);

        // 释放与后续悬停不发声。
        page.event(
            size,
            (bar.right(), y),
            &UiEvent::Release {
                button: crate::input::Button::Left,
            },
            &mut s,
        );
        page.event(size, (bar.x, y), &UiEvent::Move { x: bar.x, y }, &mut s);
        assert!(page.take_sounds().is_empty());
    }
}
