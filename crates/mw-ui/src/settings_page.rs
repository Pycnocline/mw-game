//! 设置页：分成画面、操作、可达性、声音、界面、开发者几页，每页两列控件。
//! 标题和页签固定在顶部，“完成”固定在底部；窗口太矮放不下时中间区域按行滚动并显示滚动条。

use crate::draw::Rect;
use crate::input::{Button, Key, UiEvent};
use crate::keybinds::gamepad::{GridFocus, NavDir};
use crate::scale::SETTINGS_WIDTH;
use crate::settings::{Field, Settings, HEAVY_VIEW_CHUNKS};
use crate::theme::PAD;

mod draw;
mod layout;
mod nav;

use layout::{geometry, is_audio_tab, label, max_rows, Geometry, BAR_W, CELL_H, GAP, MIN_COL};
pub use layout::{Cell, TABS};

/// 设置页中的一个实际条目：静态控件或声音页动态列出的输出设备选项。
#[derive(Clone, Debug, PartialEq, Eq)]
enum Entry {
    Cell(Cell),
    /// 输出设备选项；`None` 表示系统默认设备。
    Device(Option<String>),
}

/// 一次输入的结果，由菜单转成动作。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// 没有需要上报的变化。
    None,
    /// 设置变了。
    Changed,
    /// 点了“完成”或按了 Esc。
    Done,
    /// 点了“按键设置…”。
    OpenKeys,
    /// 点了“手柄按键…”。
    OpenPadBinds,
    /// 点了“性能测试…”。
    OpenPerf,
}

/// 设置页的状态：当前页签、滚动行数、正在拖的控件、可选的网格焦点与音频设备状态。
#[derive(Debug, Default)]
pub struct SettingsPage {
    tab: usize,
    scroll: usize,
    dragging: Option<Field>,
    bar_drag: bool,
    focus: Option<GridFocus>,
    audio_devices: Vec<String>,
    audio_notice: Option<String>,
}

impl SettingsPage {
    /// 更新声音页列出的可用输出设备名称列表。
    pub fn set_audio_devices(&mut self, devices: Vec<String>) {
        self.audio_devices = devices;
    }

    /// 设置声音页底部的设备切换或错误提示；`None` 表示清除。
    pub fn set_audio_notice(&mut self, notice: Option<String>) {
        self.audio_notice = notice;
    }

    fn geo(&self, size: (f32, f32), s: &Settings) -> Geometry {
        let cols = if (SETTINGS_WIDTH.min((size.0 - 8.0).max(120.0)) - 2.0 * PAD - BAR_W - 4.0)
            >= 2.0 * MIN_COL + GAP
        {
            2
        } else {
            1
        };
        let has_notice = self.notice(s).is_some();
        let rows_needed = max_rows(cols).max(self.entries(s).len().div_ceil(cols));
        geometry(size, rows_needed, has_notice)
    }

    /// 页脚提示：声音页是设备错误，画面页在视距过大或画面会发糊时说明原因。
    fn notice(&self, s: &Settings) -> Option<String> {
        if is_audio_tab(self.tab) {
            return self.audio_notice.clone();
        }
        let has_view = self.cells().contains(&Cell::Field(Field::RenderDistance));
        let key = match () {
            () if !has_view => return None,
            () if s.upscale.ai_active() => "settings.view.ai",
            () if s.render_distance > HEAVY_VIEW_CHUNKS => "settings.view.heavy",
            () if s.upscale.blurry() => "settings.view.blurry",
            () => return None,
        };
        Some(crate::i18n::tr(key))
    }

    fn cells(&self) -> &'static [Cell] {
        TABS[self.tab].1
    }

    fn entries(&self, s: &Settings) -> Vec<Entry> {
        let mut out: Vec<Entry> = self.cells().iter().copied().map(Entry::Cell).collect();
        if is_audio_tab(self.tab) {
            out.push(Entry::Device(None));
            for name in &self.audio_devices {
                out.push(Entry::Device(Some(name.clone())));
            }
            if let Some(cur) = s.output_device.as_deref() {
                if !self.audio_devices.iter().any(|d| d == cur) {
                    out.push(Entry::Device(Some(cur.to_owned())));
                }
            }
        }
        out
    }

    fn total_rows(&self, g: &Geometry, count: usize) -> usize {
        count.div_ceil(g.cols)
    }

    fn max_scroll(&self, g: &Geometry, count: usize) -> usize {
        self.total_rows(g, count).saturating_sub(g.visible_rows)
    }

    /// 控件在视口里的矩形；滚出视口返回 `None`。
    fn cell_rect(&self, g: &Geometry, i: usize) -> Option<Rect> {
        let (row, col) = (i / g.cols, i % g.cols);
        let r = row
            .checked_sub(self.scroll)
            .filter(|r| *r < g.visible_rows)?;
        Some(Rect::new(
            g.viewport.x + col as f32 * (g.cell_w + GAP),
            g.viewport.y + r as f32 * CELL_H,
            g.cell_w,
            CELL_H - 4.0,
        ))
    }

    fn slider(cell: Rect) -> Rect {
        Rect::new(cell.x, cell.y + 20.0, cell.w, 8.0)
    }

    /// 滚动条轨道；不需要滚动时没有。
    fn track(&self, g: &Geometry, count: usize) -> Option<Rect> {
        (self.max_scroll(g, count) > 0)
            .then(|| Rect::new(g.viewport.right() + 4.0, g.viewport.y, BAR_W, g.viewport.h))
    }

    fn drag_to(&mut self, g: &Geometry, count: usize, y: f32, track: Rect) {
        let max = self.max_scroll(g, count);
        let t = ((y - track.y) / track.h).clamp(0.0, 1.0);
        self.scroll = (t * max as f32).round() as usize;
    }

    fn apply_slider(&self, g: &Geometry, f: Field, x: f32, s: &mut Settings) {
        let i = self.cells().iter().position(|c| *c == Cell::Field(f));
        if let Some(r) = i.and_then(|i| self.cell_rect(g, i)) {
            let bar = Self::slider(r);
            s.set_fraction(f, (x - bar.x) / bar.w);
        }
    }

    /// 处理一次输入。`pointer` 是最近的鼠标位置。
    pub fn event(
        &mut self,
        size: (f32, f32),
        pointer: (f32, f32),
        ev: &UiEvent,
        s: &mut Settings,
    ) -> Outcome {
        let g = self.geo(size, s);
        let count = self.entries(s).len();
        match *ev {
            UiEvent::Move { x, y } => {
                if self.bar_drag {
                    if let Some(t) = self.track(&g, count) {
                        self.drag_to(&g, count, y, t);
                    }
                } else if let Some(f) = self.dragging {
                    self.apply_slider(&g, f, x, s);
                    return Outcome::Changed;
                }
                Outcome::None
            }
            UiEvent::Release { .. } => {
                self.dragging = None;
                self.bar_drag = false;
                Outcome::None
            }
            UiEvent::Scroll(d) => {
                let max = self.max_scroll(&g, count) as i32;
                self.scroll = (self.scroll as i32 + d.signum()).clamp(0, max) as usize;
                Outcome::None
            }
            UiEvent::Press {
                button: Button::Left,
                ..
            } => self.press(&g, pointer, s),
            UiEvent::Key(Key::Up) => {
                self.nav(size, NavDir::Up, s);
                Outcome::None
            }
            UiEvent::Key(Key::Down) => {
                self.nav(size, NavDir::Down, s);
                Outcome::None
            }
            UiEvent::Key(Key::Left) => {
                self.nav(size, NavDir::Left, s);
                Outcome::None
            }
            UiEvent::Key(Key::Right) => {
                self.nav(size, NavDir::Right, s);
                Outcome::None
            }
            UiEvent::Key(Key::Enter) => self.confirm_focus(s),
            UiEvent::Key(Key::Tab | Key::NextPage) => {
                self.switch_tab(size, 1, s);
                Outcome::None
            }
            UiEvent::Key(Key::PrevPage) => {
                self.switch_tab(size, -1, s);
                Outcome::None
            }
            _ => Outcome::None,
        }
    }

    fn press(&mut self, g: &Geometry, at: (f32, f32), s: &mut Settings) -> Outcome {
        self.focus = None;
        if g.done.contains(at.0, at.1) {
            return Outcome::Done;
        }
        if let Some(i) = g.tabs.iter().position(|r| r.contains(at.0, at.1)) {
            self.tab = i;
            self.scroll = 0;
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
            Some(Entry::Cell(Cell::Keys)) => Outcome::OpenKeys,
            Some(Entry::Cell(Cell::PadBinds)) => Outcome::OpenPadBinds,
            Some(Entry::Cell(Cell::PerfTest)) => Outcome::OpenPerf,
            Some(Entry::Cell(Cell::Field(f))) if s.upscale.locked(*f) => Outcome::None,
            Some(Entry::Cell(Cell::Field(f))) if Settings::is_toggle(*f) => {
                apply_toggle(*f, s);
                Outcome::Changed
            }
            Some(Entry::Cell(Cell::Field(f))) => {
                self.dragging = Some(*f);
                self.apply_slider(g, *f, at.0, s);
                Outcome::Changed
            }
            Some(Entry::Device(dev)) => {
                s.output_device = dev.clone();
                self.audio_notice = None;
                Outcome::Changed
            }
            None => Outcome::None,
        }
    }
}

/// 切换布尔/枚举设置项，并在切换语言时同步当前本地化器。
pub(crate) fn apply_toggle(field: Field, s: &mut Settings) {
    s.toggle(field);
    if field == Field::Language {
        crate::i18n::sync_locale(&s.locale);
    }
}
