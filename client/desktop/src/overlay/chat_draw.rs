//! 聊天框的画法：左下角的消息、输入行和补全提示。

use super::hud::label;
use super::Overlay;
use egui::{Align2, Color32, FontId, Painter, Pos2, Rect, Stroke};
use mw_chat::{Hint, Kind};
use mw_hudlayout::{Layer, Shift, Stage};
use mw_ui::i18n::tr_args;

/// 聊天框关着时消息保留的秒数和最多条数。
const FADE_SECONDS: f64 = 9.;
const FADE_LINES: usize = 8;
const OPEN_LINES: usize = 14;
/// 聊天区底边距窗口底的距离，留出快捷栏。
const BOTTOM: f32 = 92.;
/// 名字候选一次显示几行、每行多高。
const NAME_ROWS: usize = 8;
const ROW: f32 = 18.;
const HINT: Color32 = Color32::from_rgb(255, 232, 160);

fn color(kind: Kind) -> Color32 {
    match kind {
        Kind::Player => Color32::WHITE,
        Kind::System => Color32::from_rgb(190, 225, 255),
        Kind::Error => Color32::from_rgb(255, 130, 120),
        Kind::Action => Color32::from_rgb(220, 190, 255),
    }
}

impl Overlay {
    pub(super) fn draw_chat(&self, p: &Painter, stage: &mut Stage) {
        let screen = super::stage::from_layout(stage.screen());
        let open = self.chat.is_open();
        let lines = if open {
            self.chat.log.recent(OPEN_LINES, self.chat.scroll())
        } else {
            self.chat.log.fading(self.now, FADE_SECONDS, FADE_LINES)
        };
        let x = screen.left() + 12.;
        let mut bottom = screen.bottom() - BOTTOM;
        if open {
            let width = (screen.width().min(720.) - 24.).max(0.);
            let want = Rect::from_min_size(Pos2::new(x, bottom - 26.), egui::vec2(width, 26.));
            let at = super::stage::place_up(stage, "chat-input", Layer::Chat, want);
            let used = self.draw_input(p, at.min, width);
            bottom = bottom.min(at.top() + 26.);
            bottom -= used.max(64.);
        }
        for line in lines.iter().rev() {
            let age = (self.now - line.born) as f32;
            let alpha = if open {
                1.
            } else {
                ((FADE_SECONDS as f32 - age) / 1.5).clamp(0., 1.)
            };
            let c = color(line.kind);
            let c = Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), (alpha * 255.) as u8);
            let want = (Pos2::new(x, bottom), Align2::LEFT_BOTTOM);
            let who = ("chat", Layer::Chat, Shift::Up);
            let (at, anchor) = super::stage::placed_dir(p, stage, who, want, &line.text, 15.);
            let r = label(p, at, anchor, &line.text, 15., c);
            bottom = r.top() - 7.;
        }
    }

    fn draw_input(&self, p: &Painter, at: Pos2, width: f32) -> f32 {
        let font = FontId::proportional(16.);
        let rect = Rect::from_min_size(at, egui::vec2(width, 26.));
        p.rect_filled(rect, 3., Color32::from_black_alpha(190));
        p.rect_stroke(
            rect,
            3.,
            Stroke::new(1_f32, Color32::from_gray(150)),
            egui::StrokeKind::Inside,
        );
        let text = self.chat.line.text();
        let cursor = self.chat.line.cursor();
        let before: String = text.chars().take(cursor).collect();
        let origin = Pos2::new(rect.left() + 8., rect.center().y);
        p.text(
            origin,
            Align2::LEFT_CENTER,
            &text,
            font.clone(),
            Color32::WHITE,
        );
        let caret_x = origin.x
            + p.layout_no_wrap(before, font.clone(), Color32::WHITE)
                .size()
                .x;
        if (self.now * 2.) as i64 % 2 == 0 {
            p.line_segment(
                [
                    Pos2::new(caret_x, rect.top() + 4.),
                    Pos2::new(caret_x, rect.bottom() - 4.),
                ],
                Stroke::new(1.5_f32, Color32::WHITE),
            );
        }
        self.draw_hints(p, rect)
    }

    /// 画在输入行上方，返回连输入行在内占了多高。
    fn draw_hints(&self, p: &Painter, input: Rect) -> f32 {
        let (hints, picked) = self.chat.hints();
        if hints.first().is_some_and(|h| h.name.is_some()) {
            return draw_names(p, input, &hints, picked);
        }
        let shown: Vec<&str> = hints.iter().take(8).map(|h| h.line.as_str()).collect();
        if !shown.is_empty() {
            let line = tr_args("desk.chat.tab_hint", &[("list", &shown.join("   "))]);
            let at = Pos2::new(input.left(), input.top() - 4.);
            label(p, at, Align2::LEFT_BOTTOM, &line, 13., HINT);
        }
        input.height()
    }
}

/// 名字候选竖着列：标准名在前，显示名在后；Tab 选中的那行高亮。
fn draw_names(p: &Painter, input: Rect, hints: &[Hint], picked: Option<usize>) -> f32 {
    let at = picked.unwrap_or(0);
    let first = at.saturating_sub(NAME_ROWS - 1);
    let rows: Vec<_> = hints
        .iter()
        .enumerate()
        .skip(first)
        .take(NAME_ROWS)
        .collect();
    let height = rows.len() as f32 * ROW + 6.;
    let width = input.width().min(460.);
    let back = Rect::from_min_size(
        Pos2::new(input.left(), input.top() - height - 2.),
        egui::vec2(width, height),
    );
    p.rect_filled(back, 3., Color32::from_black_alpha(210));
    for (row, (i, hint)) in rows.into_iter().enumerate() {
        let Some(name) = &hint.name else { continue };
        let y = back.top() + 3. + row as f32 * ROW + ROW / 2.;
        let color = if picked == Some(i) {
            HINT
        } else {
            Color32::WHITE
        };
        let font = FontId::proportional(14.);
        let left = Pos2::new(back.left() + 8., y);
        p.text(left, Align2::LEFT_CENTER, &name.id, font.clone(), color);
        let right = Pos2::new(back.right() - 8., y);
        p.text(right, Align2::RIGHT_CENTER, &name.label, font, color);
    }
    input.height() + height + 8.
}
