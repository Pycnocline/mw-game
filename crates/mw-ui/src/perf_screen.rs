//! 性能测试页：开始、进度、结果三种样子。
//!
//! 这里只画和认点击；测试本身由宿主跑，宿主把当前状态放进 [`PerfScreen::view`]。

use crate::draw::{Align, Color, DrawList, Rect};
use crate::input::{Button, Key, UiEvent};
use crate::settings::Settings;
use crate::theme::*;
use crate::widgets::{bar, button, draw_focus_ring, panel};

/// 结果表的一行。
#[derive(Clone, Debug, PartialEq)]
pub struct PerfRow {
    /// 画面设置的名字。
    pub label: String,
    /// 各尺寸下的数字，和表头一一对应。
    pub values: Vec<String>,
}

/// 页面当前的样子。
#[derive(Clone, Debug, PartialEq)]
pub enum PerfView {
    /// 还没开始。
    Ready,
    Running {
        /// 0 到 1；还在准备测试世界时为 0。
        done: f32,
        /// 进度条下面的一句话：已用时间和预计剩余。
        status: String,
    },
    Done {
        /// 显卡名。
        adapter: String,
        /// 表头：各画面尺寸。
        columns: Vec<String>,
        rows: Vec<PerfRow>,
    },
    Failed(String),
}

/// 玩家点了什么。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PerfAction {
    Quick,
    Full,
    Cancel,
    OpenFolder,
    Back,
}

const WIDTH: f32 = 560.0;
const LINE: f32 = 18.0;
const BUTTON_H: f32 = 30.0;
const HEAD: f32 = 34.0;

/// 性能测试页。
#[derive(Debug)]
pub struct PerfScreen {
    pub view: PerfView,
    pointer: (f32, f32),
    focus: Option<usize>,
}

impl Default for PerfScreen {
    fn default() -> Self {
        Self {
            view: PerfView::Ready,
            pointer: (-1.0, -1.0),
            focus: None,
        }
    }
}

impl PerfScreen {
    fn buttons(&self) -> &'static [(PerfAction, &'static str)] {
        use PerfAction::*;
        match self.view {
            PerfView::Ready => &[
                (Quick, "ui.perf.quick"),
                (Full, "ui.perf.full"),
                (Back, "ui.perf.back"),
            ],
            PerfView::Running { .. } => &[(Cancel, "ui.perf.cancel")],
            PerfView::Done { .. } => &[(OpenFolder, "ui.perf.folder"), (Back, "ui.perf.back")],
            PerfView::Failed(_) => &[(OpenFolder, "ui.perf.folder"), (Back, "ui.perf.back")],
        }
    }

    /// 页面里按钮以上的内容，一行一条：文字和颜色。
    fn lines(&self) -> Vec<(String, Color)> {
        let tr = |key: &str| (crate::i18n::tr(key), TEXT);
        match &self.view {
            PerfView::Ready => vec![
                tr("ui.perf.intro"),
                tr("ui.perf.intro_quick"),
                tr("ui.perf.intro_full"),
                (crate::i18n::tr("ui.perf.intro_close"), WARN),
            ],
            PerfView::Running { status, .. } => vec![
                tr("ui.perf.running"),
                (status.clone(), TEXT_DIM),
                // 进度条占一行。
                (String::new(), TEXT),
            ],
            PerfView::Done { adapter, .. } => vec![
                (adapter.clone(), TEXT_DIM),
                (crate::i18n::tr("ui.perf.note"), TEXT_DIM),
            ],
            PerfView::Failed(why) => std::iter::once((crate::i18n::tr("ui.perf.failed"), WARN))
                .chain(why.lines().map(|l| (l.to_owned(), TEXT_DIM)))
                .collect(),
        }
    }

    fn table_rows(&self) -> usize {
        match &self.view {
            PerfView::Done { rows, .. } => rows.len() + 1,
            _ => 0,
        }
    }

    fn panel_rect(&self, size: (f32, f32)) -> Rect {
        let w = WIDTH.min(size.0 - 8.0);
        let body = (self.lines().len() + self.table_rows()) as f32 * LINE;
        let h = HEAD + body + BUTTON_H + 3.0 * PAD;
        Rect::new(
            ((size.0 - w) / 2.0).floor(),
            ((size.1 - h) / 2.0).floor().max(0.0),
            w,
            h,
        )
    }

    fn button_rect(&self, size: (f32, f32), i: usize) -> Rect {
        let p = self.panel_rect(size);
        let n = self.buttons().len() as f32;
        let w = (p.w - PAD * (n + 1.0)) / n;
        Rect::new(
            p.x + PAD + i as f32 * (w + PAD),
            p.bottom() - BUTTON_H - PAD,
            w,
            BUTTON_H,
        )
    }

    /// 处理一次输入。
    pub fn event(&mut self, size: (f32, f32), ev: &UiEvent) -> Option<PerfAction> {
        let count = self.buttons().len();
        match *ev {
            UiEvent::Move { x, y } => {
                self.pointer = (x, y);
                self.focus = None;
                None
            }
            UiEvent::Press {
                button: Button::Left,
                ..
            } => {
                let hit = (0..count).find(|&i| {
                    self.button_rect(size, i)
                        .contains(self.pointer.0, self.pointer.1)
                })?;
                self.focus = None;
                Some(self.buttons()[hit].0)
            }
            UiEvent::Key(Key::Escape) => Some(match self.view {
                PerfView::Running { .. } => PerfAction::Cancel,
                _ => PerfAction::Back,
            }),
            UiEvent::Key(Key::Left | Key::Up) => {
                self.focus = Some(self.focus.map_or(0, |i| (i + count - 1) % count));
                None
            }
            UiEvent::Key(Key::Right | Key::Down | Key::Tab) => {
                self.focus = Some(self.focus.map_or(0, |i| (i + 1) % count));
                None
            }
            UiEvent::Key(Key::Enter) => {
                let i = self.focus.take()?;
                self.buttons().get(i).map(|b| b.0)
            }
            _ => None,
        }
    }

    pub fn draw(&self, size: (f32, f32), settings: &Settings, out: &mut DrawList) {
        out.look = settings.look();
        out.fill(Rect::new(0.0, 0.0, size.0, size.1), SCRIM);
        let p = self.panel_rect(size);
        panel(out, p, &crate::i18n::tr("ui.perf.title"));
        let mut y = p.y + HEAD;
        for (text, color) in self.lines() {
            out.text(p.x + PAD, y, &text, TEXT_SIZE, color, Align::Left);
            y += LINE;
        }
        if let PerfView::Running { done, .. } = self.view {
            let r = Rect::new(p.x + PAD, y - LINE + 4.0, p.w - 2.0 * PAD, 10.0);
            bar(out, r, done, ACCENT);
        }
        if let PerfView::Done { columns, rows, .. } = &self.view {
            // 名字占左边四成，数字列平分其余。
            let name_w = (p.w - 2.0 * PAD) * 0.4;
            let col_w = (p.w - 2.0 * PAD - name_w) / columns.len().max(1) as f32;
            let right = |i: usize| p.x + PAD + name_w + (i + 1) as f32 * col_w;
            for (i, head) in columns.iter().enumerate() {
                out.text(right(i), y, head, TEXT_SIZE, ACCENT, Align::Right);
            }
            y += LINE;
            for row in rows {
                out.text(p.x + PAD, y, &row.label, TEXT_SIZE, TEXT, Align::Left);
                for (i, v) in row.values.iter().enumerate() {
                    out.text(right(i), y, v, TEXT_SIZE, TEXT, Align::Right);
                }
                y += LINE;
            }
        }
        for (i, (_, key)) in self.buttons().iter().enumerate() {
            let r = self.button_rect(size, i);
            let hover = r.contains(self.pointer.0, self.pointer.1) || self.focus == Some(i);
            button(out, r, &crate::i18n::tr(key), hover, true);
            if self.focus == Some(i) {
                draw_focus_ring(out, r);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZE: (f32, f32) = (960.0, 600.0);

    fn click(screen: &mut PerfScreen, i: usize) -> Option<PerfAction> {
        let r = screen.button_rect(SIZE, i);
        let (x, y) = (r.x + r.w / 2.0, r.y + r.h / 2.0);
        screen.event(SIZE, &UiEvent::Move { x, y });
        screen.event(
            SIZE,
            &UiEvent::Press {
                button: Button::Left,
                shift: false,
            },
        )
    }

    #[test]
    fn buttons_follow_the_view_and_escape_cancels_only_a_run() {
        let mut s = PerfScreen::default();
        assert_eq!(click(&mut s, 0), Some(PerfAction::Quick));
        assert_eq!(click(&mut s, 2), Some(PerfAction::Back));
        let esc = UiEvent::Key(Key::Escape);
        assert_eq!(s.event(SIZE, &esc), Some(PerfAction::Back));
        s.view = PerfView::Running {
            done: 0.5,
            status: String::new(),
        };
        assert_eq!(click(&mut s, 0), Some(PerfAction::Cancel));
        assert_eq!(s.event(SIZE, &esc), Some(PerfAction::Cancel));
    }

    #[test]
    fn the_longest_table_fits_the_smallest_window() {
        let row = PerfRow {
            label: String::new(),
            values: Vec::new(),
        };
        let s = PerfScreen {
            view: PerfView::Done {
                adapter: String::new(),
                columns: Vec::new(),
                rows: vec![row; 16],
            },
            ..PerfScreen::default()
        };
        assert!(s.panel_rect(SIZE).h <= SIZE.1);
    }
}
