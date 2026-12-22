//! 站点页：几行状态和一列按钮，给基因实验室这类站点用。
//!
//! 界面不认识站点规则。外壳给出已本地化的行与按钮文字，点按钮只回报序号
//! （[`UiAction::SitePress`]），页面不关，外壳执行后重新摆页。
//! 行太多放不下时只显示一屏，用滚轮或翻页键滚动。

use crate::action::UiAction;
use crate::draw::{Align, DrawList, Rect};
use crate::input::{Button, Key, UiEvent};
use crate::machine::Tone;
use crate::site_diagram::{self, Layer};
use crate::theme::*;
use crate::widgets::{button, panel};

const WIDTH: f32 = 360.0;
const ROW_H: f32 = 20.0;
const BTN_H: f32 = 26.0;
const GAP: f32 = 4.0;
/// 行很多时至少显示这么多行。
const MIN_ROWS: usize = 4;
/// 按钮超过这么多时排成两列，窗口加宽。
const ONE_COLUMN: usize = 10;
const WIDE: f32 = 460.0;

fn columns(buttons: usize) -> usize {
    if buttons > ONE_COLUMN {
        2
    } else {
        1
    }
}

pub struct SiteScreen {
    title: String,
    rows: Vec<String>,
    /// 每行状态的性质；缺省或 [`Tone::Quiet`] 的行不画色块。
    tones: Vec<Tone>,
    layers: Vec<Layer>,
    buttons: Vec<String>,
    rect: Rect,
    /// 一屏显示的行数，以及第一行的序号。
    shown: usize,
    first: usize,
    size: (f32, f32),
    pointer: (f32, f32),
}

impl SiteScreen {
    pub fn new(size: (f32, f32), title: String, rows: Vec<String>, buttons: Vec<String>) -> Self {
        // 按钮行数，加一行“关闭”。
        let lines_of_buttons = buttons.len().div_ceil(columns(buttons.len())) + 1;
        let fixed = 28.0 + lines_of_buttons as f32 * (BTN_H + GAP) + 2.0 * PAD;
        let width = if columns(buttons.len()) > 1 {
            WIDE
        } else {
            WIDTH
        };
        let fit = ((size.1 - fixed) / ROW_H).max(0.0) as usize;
        // 放不下时留一行给“第几行 / 共几行”。
        let shown = if rows.len() <= fit {
            rows.len()
        } else {
            fit.saturating_sub(1).max(MIN_ROWS)
        };
        let lines = shown + usize::from(shown < rows.len());
        let h = fixed + lines as f32 * ROW_H;
        let rect = Rect::new(
            ((size.0 - width) / 2.0).floor().max(0.0),
            ((size.1 - h) / 2.0).floor().max(0.0),
            width,
            h,
        );
        Self {
            title,
            rows,
            tones: Vec::new(),
            layers: Vec::new(),
            buttons,
            rect,
            shown,
            first: 0,
            size,
            pointer: (0.0, 0.0),
        }
    }

    pub(crate) fn set_tones(&mut self, tones: Vec<Tone>) {
        self.tones = tones;
    }

    /// 在文字行和按钮之间放一张分层图，窗口跟着变高并保持居中。
    pub(crate) fn set_layers(&mut self, layers: Vec<Layer>) {
        let extra = site_diagram::height(&layers, self.rect.w - 2.0 * PAD);
        self.layers = layers;
        self.rect.h += extra + PAD;
        self.rect.y = ((self.size.1 - self.rect.h) / 2.0).floor().max(0.0);
    }

    fn rows_bottom(&self) -> f32 {
        let lines = self.shown + usize::from(self.shown < self.rows.len());
        self.rect.y + 28.0 + lines as f32 * ROW_H
    }

    fn scroll(&mut self, by: i64) {
        let max = (self.rows.len() - self.shown) as i64;
        self.first = (self.first as i64 + by).clamp(0, max) as usize;
    }

    pub(crate) fn keep_pointer(&mut self, old: &Self) {
        self.pointer = old.pointer;
        // 同一页刷新时滚动位置也保留。
        if self.title == old.title {
            self.first = old.first.min(self.rows.len() - self.shown);
        }
    }

    /// 第 `i` 个按钮的矩形；序号等于按钮数时是“关闭”。
    pub fn button_rect(&self, i: usize) -> Rect {
        let mut top = self.rows_bottom() + PAD;
        if !self.layers.is_empty() {
            top += site_diagram::height(&self.layers, self.rect.w - 2.0 * PAD) + PAD;
        }
        let n = self.buttons.len();
        let cols = columns(n);
        let full = self.rect.w - 2.0 * PAD;
        // “关闭”独占最后一行。
        let (line, col, w) = if i >= n {
            (n.div_ceil(cols), 0, full)
        } else {
            let w = (full - GAP * (cols - 1) as f32) / cols as f32;
            (i / cols, i % cols, w)
        };
        Rect::new(
            self.rect.x + PAD + col as f32 * (w + GAP),
            top + line as f32 * (BTN_H + GAP),
            w,
            BTN_H,
        )
    }

    pub fn event(&mut self, ev: &UiEvent) -> Vec<UiAction> {
        match *ev {
            UiEvent::Key(Key::Escape | Key::Enter) => return vec![UiAction::Closed],
            UiEvent::Move { x, y } => self.pointer = (x, y),
            UiEvent::Scroll(d) => self.scroll(i64::from(d)),
            UiEvent::Key(Key::Up) => self.scroll(-1),
            UiEvent::Key(Key::Down) => self.scroll(1),
            UiEvent::Key(Key::PrevPage) => self.scroll(-(self.shown as i64)),
            UiEvent::Key(Key::NextPage) => self.scroll(self.shown as i64),
            UiEvent::Press {
                button: Button::Left,
                ..
            } => {
                let (x, y) = self.pointer;
                let hit = (0..=self.buttons.len()).find(|&i| self.button_rect(i).contains(x, y));
                match hit {
                    Some(i) if i == self.buttons.len() => return vec![UiAction::Closed],
                    Some(i) => return vec![UiAction::SitePress(i)],
                    None => {}
                }
            }
            _ => {}
        }
        vec![]
    }

    pub fn draw(&self, out: &mut DrawList) {
        out.fill(Rect::new(0.0, 0.0, self.size.0, self.size.1), SCRIM);
        panel(out, self.rect, &self.title);
        let visible = self.rows.iter().enumerate().skip(self.first);
        for (line, (i, row)) in visible.take(self.shown).enumerate() {
            let y = self.rect.y + 28.0 + line as f32 * ROW_H;
            let mut x = self.rect.x + PAD;
            let tone = self.tones.get(i).copied().unwrap_or_default();
            if let Some(color) = crate::machine_status::color(tone) {
                out.fill(Rect::new(x, y + 1.0, 5.0, TEXT_SIZE), color);
                x += 10.0;
            }
            out.text(x, y, row, TEXT_SIZE, TEXT, Align::Left);
        }
        if self.shown < self.rows.len() {
            let text = format!(
                "▲▼ {}–{} / {}",
                self.first + 1,
                self.first + self.shown,
                self.rows.len()
            );
            let x = self.rect.x + self.rect.w - PAD;
            let y = self.rows_bottom() - ROW_H;
            out.text(x, y, &text, TEXT_SIZE, TEXT, Align::Right);
        }
        let origin = (self.rect.x + PAD, self.rows_bottom() + PAD);
        site_diagram::draw(out, &self.layers, origin, self.rect.w - 2.0 * PAD);
        let close = crate::i18n::tr("ui.label.close");
        let labels = self.buttons.iter().chain(std::iter::once(&close));
        for (i, label) in labels.enumerate() {
            let r = self.button_rect(i);
            button(
                out,
                r,
                label,
                r.contains(self.pointer.0, self.pointer.1),
                true,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn click(s: &mut SiteScreen, r: Rect) -> Vec<UiAction> {
        s.event(&UiEvent::Move {
            x: r.x + 1.0,
            y: r.y + 1.0,
        });
        s.event(&UiEvent::Press {
            button: Button::Left,
            shift: false,
        })
    }

    #[test]
    fn long_pages_fit_the_screen_and_scroll() {
        let rows: Vec<String> = (0..40).map(|i| i.to_string()).collect();
        let new = || SiteScreen::new((800.0, 600.0), "t".into(), rows.clone(), Vec::new());
        let mut s = new();
        assert!(s.rect.h <= 600.0 && s.shown < 40);
        s.event(&UiEvent::Scroll(100));
        assert_eq!(s.first, 40 - s.shown);
        let mut again = new();
        again.keep_pointer(&s);
        assert_eq!(again.first, s.first);
        s.event(&UiEvent::Key(Key::Up));
        assert_eq!(s.first, 39 - s.shown);
    }

    #[test]
    fn buttons_report_their_index_and_the_last_one_closes() {
        let mut s = SiteScreen::new(
            (800.0, 600.0),
            "t".into(),
            vec!["r".into()],
            vec!["a".into(), "b".into()],
        );
        let (second, close) = (s.button_rect(1), s.button_rect(2));
        assert_eq!(click(&mut s, second), [UiAction::SitePress(1)]);
        assert_eq!(click(&mut s, close), [UiAction::Closed]);
    }

    #[test]
    fn many_buttons_take_two_columns_and_stay_on_screen() {
        let buttons: Vec<String> = (0..25).map(|i| i.to_string()).collect();
        let mut s = SiteScreen::new((1280.0, 720.0), "t".into(), vec!["r".into(); 7], buttons);
        let close = s.button_rect(25);
        assert!(close.y + close.h <= 720.0);
        let (left, right) = (s.button_rect(0), s.button_rect(1));
        assert!(left.y == right.y && right.x > left.x + left.w);
        assert!(close.w > left.w);
        let last = s.button_rect(24);
        assert_eq!(click(&mut s, last), [UiAction::SitePress(24)]);
        assert_eq!(click(&mut s, close), [UiAction::Closed]);
    }
}
