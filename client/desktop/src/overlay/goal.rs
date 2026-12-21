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

    pub(super) fn draw_goal(&self, p: &Painter, info: &HudInfo) {
        let Some(step) = self
            .goal
            .current()
            .filter(|_| !info.creative && !self.debug)
        else {
            return;
        };
        const KEYS: [&str; FIRST_LINE_STEPS] = [
            "desk.goal.bench",
            "desk.goal.furnace",
            "desk.goal.ingots",
            "desk.goal.power",
            "desk.goal.crusher",
            "desk.goal.pipes",
            "desk.goal.line",
        ];
        let (n, total) = ((step + 1).to_string(), FIRST_LINE_STEPS.to_string());
        let title = tr_args("desk.goal.title", &[("n", &n), ("total", &total)]);
        let top = if info.show_fps { 36. } else { 12. };
        let first = label(
            p,
            Pos2::new(12., top),
            Align2::LEFT_TOP,
            &title,
            15.,
            Color32::from_rgb(255, 232, 160),
        );
        let at = Pos2::new(12., first.bottom() + 5.);
        label(
            p,
            at,
            Align2::LEFT_TOP,
            &tr(KEYS[step]),
            14.,
            Color32::WHITE,
        );
    }
}
