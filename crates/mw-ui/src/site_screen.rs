//! 站点页：几行状态和一列按钮，给基因实验室这类站点用。
//!
//! 界面不认识站点规则。外壳给出已本地化的行与按钮文字，点按钮只回报序号
//! （[`UiAction::SitePress`]），页面不关，外壳执行后重新摆页。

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

pub struct SiteScreen {
    title: String,
    rows: Vec<String>,
    /// 每行状态的性质；缺省或 [`Tone::Quiet`] 的行不画色块。
    tones: Vec<Tone>,
    layers: Vec<Layer>,
    buttons: Vec<String>,
    rect: Rect,
    size: (f32, f32),
    pointer: (f32, f32),
}

impl SiteScreen {
    pub fn new(size: (f32, f32), title: String, rows: Vec<String>, buttons: Vec<String>) -> Self {
        let h = 28.0
            + rows.len() as f32 * ROW_H
            + (buttons.len() + 1) as f32 * (BTN_H + GAP)
            + 2.0 * PAD;
        let rect = Rect::new(
            ((size.0 - WIDTH) / 2.0).floor().max(0.0),
            ((size.1 - h) / 2.0).floor().max(0.0),
            WIDTH,
            h,
        );
        Self {
            title,
            rows,
            tones: Vec::new(),
            layers: Vec::new(),
            buttons,
            rect,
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
        self.rect.y + 28.0 + self.rows.len() as f32 * ROW_H
    }

    pub(crate) fn keep_pointer(&mut self, old: &Self) {
        self.pointer = old.pointer;
    }

    /// 第 `i` 个按钮的矩形；序号等于按钮数时是“关闭”。
    pub fn button_rect(&self, i: usize) -> Rect {
        let mut top = self.rows_bottom() + PAD;
        if !self.layers.is_empty() {
            top += site_diagram::height(&self.layers, self.rect.w - 2.0 * PAD) + PAD;
        }
        Rect::new(
            self.rect.x + PAD,
            top + i as f32 * (BTN_H + GAP),
            self.rect.w - 2.0 * PAD,
            BTN_H,
        )
    }

    pub fn event(&mut self, ev: &UiEvent) -> Vec<UiAction> {
        match *ev {
            UiEvent::Key(Key::Escape | Key::Enter) => return vec![UiAction::Closed],
            UiEvent::Move { x, y } => self.pointer = (x, y),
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
        for (i, row) in self.rows.iter().enumerate() {
            let y = self.rect.y + 28.0 + i as f32 * ROW_H;
            let mut x = self.rect.x + PAD;
            let tone = self.tones.get(i).copied().unwrap_or_default();
            if let Some(color) = crate::machine_status::color(tone) {
                out.fill(Rect::new(x, y + 1.0, 5.0, TEXT_SIZE), color);
                x += 10.0;
            }
            out.text(x, y, row, TEXT_SIZE, TEXT, Align::Left);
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
}
