//! 左上角的开局目标提示。进度存在世界目录的 `first_line.txt`，只在生存模式显示。

use super::hud::{label, HudInfo};
use super::Overlay;
use egui::{Align2, Color32, Painter, Pos2};
use mw_play::first_line::{FirstLine, FIRST_LINE_STEPS};
use mw_ui::i18n::{tr, tr_args};
use std::path::Path;

const FILE: &str = "first_line.txt";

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

    fn draw_trial(&self, p: &Painter, info: &HudInfo, id: &str, note: Option<&str>) {
        let top = if info.fps_line.is_some() { 36. } else { 12. };
        let name = tr(&format!("ui.trial.{id}.name"));
        let title = format!("{} · {name}", tr("desk.trial.label"));
        let gold = Color32::from_rgb(255, 232, 160);
        let first = label(p, Pos2::new(12., top), Align2::LEFT_TOP, &title, 15., gold);
        let font = egui::FontId::proportional(14.);
        let mut hint = tr(&format!("ui.trial.{id}.hint"));
        if let Some(note) = note {
            hint = format!("{note}\n{hint}");
        }
        let text = p.layout(hint, font, Color32::WHITE, 360.);
        let at = Pos2::new(12., first.bottom() + 5.);
        let back = egui::Rect::from_min_size(at, text.size()).expand(4.);
        p.rect_filled(back, 3., Color32::from_black_alpha(110));
        p.galley(at, text, Color32::WHITE);
    }

    pub(super) fn draw_goal(&self, p: &Painter, info: &HudInfo) {
        if let Some((id, note)) = &self.trial {
            if !self.debug {
                self.draw_trial(p, info, id, note.as_deref());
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
        let top = if info.fps_line.is_some() { 36. } else { 12. };
        let first = label(
            p,
            Pos2::new(12., top),
            Align2::LEFT_TOP,
            &title,
            15.,
            Color32::from_rgb(255, 232, 160),
        );
        let at = Pos2::new(12., first.bottom() + 5.);
        // 提示长了要折行，窄窗口里不能伸进准星和右侧小地图。
        let font = egui::FontId::proportional(14.);
        let text = p.layout(tr(KEYS[step]), font, Color32::WHITE, 400.);
        let back = egui::Rect::from_min_size(at, text.size()).expand(4.);
        p.rect_filled(back, 3., Color32::from_black_alpha(110));
        p.galley(at, text, Color32::WHITE);
    }
}
