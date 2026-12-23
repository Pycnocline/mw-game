//! 储罐页：只读，列出一根连柱里每个罐的液体和存量。
//!
//! 界面不认识物流包，也不认识液体表。它拿到外壳排好的行（已本地化的文字、满度、是否是
//! 玩家看着的那一格）和一行合计，只负责画出来；Esc、回车或点“关闭”都只关页，不产生设置。

use crate::action::UiAction;
use crate::draw::{Align, Color, DrawList, Rect};
use crate::input::{Button, Key, UiEvent};
use crate::theme::*;
use crate::ui_audio::UiSound;
use crate::widgets::{button, panel};

/// 连柱里的一格：文字、满度（0 到 1）与是否是玩家看着的那一格。
#[derive(Clone, Debug, PartialEq)]
pub struct TankRow {
    pub label: String,
    pub fill: f32,
    pub marked: bool,
    /// 液体颜色。
    pub color: Color,
}

const WIDTH: f32 = 300.0;
const ROW_H: f32 = 36.0;
const BAR_H: f32 = 8.0;

pub struct TankScreen {
    title: String,
    rows: Vec<TankRow>,
    total: String,
    rect: Rect,
    size: (f32, f32),
    pointer: (f32, f32),
    sounds: Vec<UiSound>,
}

impl TankScreen {
    /// `rows` 自上而下排列（外壳把连柱反过来给，最上面的罐在最上）；`total` 是合计一行。
    pub fn new(size: (f32, f32), title: String, rows: Vec<TankRow>, total: String) -> Self {
        let h = 28.0 + rows.len() as f32 * ROW_H + 24.0 + BAR_H + 26.0 + 2.0 * PAD;
        let rect = Rect::new(
            ((size.0 - WIDTH) / 2.0).floor().max(0.0),
            ((size.1 - h) / 2.0).floor().max(0.0),
            WIDTH,
            h,
        );
        Self {
            title,
            rows,
            total,
            rect,
            size,
            pointer: (0.0, 0.0),
            sounds: Vec::new(),
        }
    }

    /// 取出并清空本页待播放的界面音效事件。
    pub fn take_sounds(&mut self) -> Vec<UiSound> {
        std::mem::take(&mut self.sounds)
    }

    /// 画出来的各行，自上而下。
    pub fn rows(&self) -> &[TankRow] {
        &self.rows
    }

    fn close_button(&self) -> Rect {
        Rect::new(
            self.rect.x + PAD,
            self.rect.bottom() - PAD - 26.0,
            self.rect.w - 2.0 * PAD,
            26.0,
        )
    }

    pub fn event(&mut self, ev: &UiEvent) -> Vec<UiAction> {
        match *ev {
            UiEvent::Key(Key::Escape | Key::Enter) => {
                self.sounds.push(UiSound::Back);
                return vec![UiAction::Closed];
            }
            UiEvent::Move { x, y } => self.pointer = (x, y),
            UiEvent::Press {
                button: Button::Left,
                ..
            } if self.close_button().contains(self.pointer.0, self.pointer.1) => {
                self.sounds.push(UiSound::Back);
                return vec![UiAction::Closed];
            }
            _ => {}
        }
        vec![]
    }

    /// 合计条：按每格的液体颜色从左到右接起来，一格占总长的等分。
    fn draw_total(&self, out: &mut DrawList, y: f32) {
        let bar = Rect::new(self.rect.x + PAD, y, self.rect.w - 2.0 * PAD, BAR_H);
        out.fill(bar, SLOT);
        let share = bar.w / self.rows.len().max(1) as f32;
        let mut x = bar.x;
        for row in self.rows.iter().rev() {
            let w = share * row.fill.clamp(0.0, 1.0);
            if w > 0.0 {
                out.fill(Rect::new(x, bar.y, w, bar.h), row.color);
                x += w;
            }
        }
        out.frame(bar, PANEL_EDGE, 1.0);
    }

    pub fn draw(&self, out: &mut DrawList) {
        out.fill(Rect::new(0.0, 0.0, self.size.0, self.size.1), SCRIM);
        panel(out, self.rect, &self.title);
        for (i, row) in self.rows.iter().enumerate() {
            let y = self.rect.y + 28.0 + i as f32 * ROW_H;
            let x = self.rect.x + PAD;
            let w = self.rect.w - 2.0 * PAD;
            let cell = Rect::new(x, y, w, ROW_H - 4.0);
            out.fill(cell, SLOT);
            out.frame(
                cell,
                if row.marked { ACCENT } else { PANEL_EDGE },
                if row.marked { 2.0 } else { 1.0 },
            );
            out.text(x + 6.0, y + 4.0, &row.label, TEXT_SIZE, TEXT, Align::Left);
            let bar = Rect::new(x + 6.0, y + ROW_H - 4.0 - BAR_H - 3.0, w - 12.0, BAR_H);
            out.fill(bar, SLOT);
            let fill = row.fill.clamp(0.0, 1.0);
            if fill > 0.0 {
                out.fill(Rect::new(bar.x, bar.y, bar.w * fill, bar.h), row.color);
            }
            out.frame(bar, PANEL_EDGE, 1.0);
        }
        let y = self.rect.y + 28.0 + self.rows.len() as f32 * ROW_H + 4.0;
        out.text(
            self.rect.x + PAD,
            y,
            &self.total,
            TEXT_SIZE,
            TEXT_DIM,
            Align::Left,
        );
        self.draw_total(out, y + TEXT_SIZE + 6.0);
        let close = self.close_button();
        button(
            out,
            close,
            &crate::i18n::tr("ui.label.close"),
            close.contains(self.pointer.0, self.pointer.1),
            true,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::draw::DrawCmd;
    use crate::skin::Look;

    fn sample() -> TankScreen {
        TankScreen::new(
            (800.0, 600.0),
            "储罐".into(),
            vec![TankRow {
                label: "水 500mL".into(),
                fill: 0.5,
                marked: true,
                color: Color::rgb(0x3a82c4),
            }],
            "合计 500mL".into(),
        )
    }

    #[test]
    fn light_look_uses_slot_trough_instead_of_dark_edge() {
        let s = sample();
        let p = Look::Light.palette().unwrap();
        let mut out = DrawList {
            look: Look::Light,
            ..Default::default()
        };
        s.draw(&mut out);
        assert!(out
            .cmds
            .iter()
            .all(|c| !matches!(c, DrawCmd::Fill { color, .. } if *color == p.edge)));
        assert!(out
            .cmds
            .iter()
            .any(|c| matches!(c, DrawCmd::Fill { color, .. } if *color == p.well)));
    }

    #[test]
    fn close_emits_back_sound_once_and_draw_stays_silent() {
        let mut s = sample();
        let mut out = DrawList::default();
        s.draw(&mut out);
        s.event(&UiEvent::Move { x: 10.0, y: 10.0 });
        assert!(s.take_sounds().is_empty());
        assert_eq!(s.event(&UiEvent::Key(Key::Escape)), vec![UiAction::Closed]);
        assert_eq!(s.take_sounds(), vec![UiSound::Back]);
        assert!(s.take_sounds().is_empty());
    }
}
