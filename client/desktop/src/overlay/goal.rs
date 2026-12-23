//! 左上角的开局目标提示。进度存在世界目录的 `first_line.txt`，只在生存模式显示。

use super::hud::HudInfo;
use super::stage::to_layout;
use super::Overlay;
use egui::{Align2, Color32, FontId, Painter, Pos2, Rect, Stroke, StrokeKind};
use mw_hudlayout::{Layer, Stage};
use mw_play::first_line::{FirstLine, FIRST_LINE_STEPS};
use mw_ui::i18n::{tr, tr_args};
use std::path::Path;

const FILE: &str = "first_line.txt";
/// HUD 标签外边距（文字与像素描边之间的留白）。
pub(super) const LABEL_PAD: egui::Vec2 = egui::vec2(6., 2.);
const TITLE_GOLD: Color32 = Color32::from_rgb(255, 232, 160);
const BODY_TEXT: Color32 = Color32::from_rgb(
    mw_ui::theme::TEXT.0,
    mw_ui::theme::TEXT.1,
    mw_ui::theme::TEXT.2,
);

fn theme_c32(c: mw_ui::draw::Color, alpha: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(c.0, c.1, c.2, alpha)
}

/// 像素硬边 HUD 底板：深青灰半透明底、暗描边、上左细高光，可选暖铜左强调条。
pub(super) fn paint_chip(p: &Painter, outer: Rect, accent: bool) {
    let bg = theme_c32(mw_ui::theme::PANEL, 198);
    let edge = theme_c32(mw_ui::theme::PANEL_EDGE, 230);
    let light = theme_c32(mw_ui::theme::PANEL_LIGHT, 150);
    p.rect_filled(outer, 0., bg);
    p.rect_stroke(outer, 0., Stroke::new(1.0_f32, edge), StrokeKind::Inside);
    let inner = outer.shrink(1.);
    if inner.width() > 0. && inner.height() > 0. {
        p.line_segment(
            [inner.left_top(), inner.right_top()],
            Stroke::new(1.0_f32, light),
        );
        p.line_segment(
            [inner.left_top(), inner.left_bottom()],
            Stroke::new(1.0_f32, light),
        );
    }
    if accent && outer.height() > 2. {
        let bar = Rect::from_min_size(outer.min, egui::vec2(2., outer.height()));
        p.rect_filled(bar, 0., theme_c32(mw_ui::theme::ACCENT, 240));
    }
}

/// 带暖铜左强调条的 HUD 标签（用于通知与目标标题）。
pub(super) fn label_accent(
    p: &Painter,
    at: Pos2,
    anchor: Align2,
    text: &str,
    size: f32,
    color: Color32,
) -> Rect {
    let galley = p.layout_no_wrap(text.to_string(), FontId::proportional(size), color);
    let rect = anchor.anchor_size(at, galley.size());
    paint_chip(p, rect.expand2(LABEL_PAD), true);
    p.galley(rect.min, galley, color);
    rect
}

/// 计算左上角目标/试玩卡片的最大折行宽度：避开准星中心区与右侧已占元素。
pub(super) fn goal_wrap_width(stage: &Stage, text_left: f32, max_w: f32) -> f32 {
    let screen = super::stage::from_layout(stage.screen());
    let mut right_limit = screen.right() - 12.;
    if screen.width() > 0. {
        right_limit = right_limit.min(screen.center().x - super::stage::CROSSHAIR_HALF);
    }
    for e in stage.entries() {
        if matches!(e.id, "minimap" | "coords" | "clock") {
            right_limit = right_limit.min(e.rect.x - 8.);
        }
    }
    (right_limit - text_left - LABEL_PAD.x).min(max_w).max(1.)
}

/// 绘制左上角标题 + 折行正文卡片，并向 `Stage` 登记占位矩形。
pub(super) fn draw_goal_card(
    p: &Painter,
    stage: &mut Stage,
    ids: (&'static str, &'static str),
    title: &str,
    body: &str,
    max_w: f32,
) -> Option<(Rect, Rect)> {
    let screen = super::stage::from_layout(stage.screen());
    if screen.width() < 80. || screen.height() < 60. {
        return None;
    }
    let text_left = 12.;
    let wrap_w = goal_wrap_width(stage, text_left, max_w);
    let top = stage
        .entries()
        .iter()
        .find(|e| e.id == "fps")
        .map_or(12. - LABEL_PAD.y, |e| e.rect.bottom() + 4.);

    let title_galley = p.layout(
        title.to_string(),
        FontId::proportional(15.),
        TITLE_GOLD,
        wrap_w,
    );
    let title_at = Pos2::new(text_left, top + LABEL_PAD.y);
    let title_outer = Rect::from_min_size(title_at, title_galley.size()).expand2(LABEL_PAD);
    paint_chip(p, title_outer, true);
    p.galley(title_at, title_galley, TITLE_GOLD);
    stage.reserve(ids.0, Layer::Hud, to_layout(title_outer));

    let body_galley = p.layout(
        body.to_string(),
        FontId::proportional(14.),
        BODY_TEXT,
        wrap_w,
    );
    let body_at = Pos2::new(text_left, title_outer.bottom() + 3. + LABEL_PAD.y);
    let body_outer = Rect::from_min_size(body_at, body_galley.size()).expand2(LABEL_PAD);
    paint_chip(p, body_outer, false);
    p.galley(body_at, body_galley, BODY_TEXT);
    stage.reserve(ids.1, Layer::Hud, to_layout(body_outer));
    Some((title_outer, body_outer))
}

pub(super) fn load(world: Option<&Path>) -> FirstLine {
    world
        .and_then(|w| std::fs::read_to_string(w.join(FILE)).ok())
        .map_or_else(FirstLine::default, |t| FirstLine::from_text(&t))
}

impl Overlay {
    /// 按背包和产线现状推进目标，有变化就写盘。
    pub fn update_goal(&mut self, has: impl Fn(&str) -> bool, running: impl FnOnce() -> bool) {
        let before = self.goal;
        let Some(step) = before.current() else { return };
        self.goal.note_items(has);
        if step + 1 == FIRST_LINE_STEPS && running() {
            self.goal.note_running();
        }
        if self.goal != before {
            if let Some(w) = self.world.as_deref() {
                let _ = std::fs::write(w.join(FILE), self.goal.to_text());
            }
        }
    }

    /// 左上角换成试玩场景的提示，不再显示开局目标。
    #[cfg(feature = "trials")]
    pub fn show_trial(&mut self, id: &'static str, note: Option<String>) {
        self.trial = Some((id, note));
    }

    fn draw_trial(&self, p: &Painter, stage: &mut Stage, id: &str, note: Option<&str>) {
        let name = tr(&format!("ui.trial.{id}.name"));
        let title = format!("{} · {name}", tr("desk.trial.label"));
        let mut hint = tr(&format!("ui.trial.{id}.hint"));
        if let Some(note) = note {
            hint = format!("{note}\n{hint}");
        }
        draw_goal_card(p, stage, ("trial_title", "trial_body"), &title, &hint, 360.);
    }

    pub(super) fn draw_goal(&self, p: &Painter, stage: &mut Stage, info: &HudInfo) {
        if let Some((id, note)) = &self.trial {
            if !self.debug {
                self.draw_trial(p, stage, id, note.as_deref());
            }
            return;
        }
        let Some(step) = self
            .goal
            .current()
            .filter(|_| !info.creative && !self.debug)
        else {
            return;
        };
        const KEYS: [&str; FIRST_LINE_STEPS] = [
            "desk.goal.bench",
            "desk.goal.pick",
            "desk.goal.chest",
            "desk.goal.furnace",
            "desk.goal.copper_pick",
            "desk.goal.iron",
            "desk.goal.power",
            "desk.goal.crusher",
            "desk.goal.pipes",
            "desk.goal.line",
        ];
        let (n, total) = ((step + 1).to_string(), FIRST_LINE_STEPS.to_string());
        let title = tr_args("desk.goal.title", &[("n", &n), ("total", &total)]);
        draw_goal_card(
            p,
            stage,
            ("goal_title", "goal_body"),
            &title,
            &tr(KEYS[step]),
            400.,
        );
    }
}
