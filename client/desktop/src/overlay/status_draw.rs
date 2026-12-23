//! 左下角的状态行：模式、飞行、疾跑、速度倍率。位置经 `Stage` 避开快捷栏。

use super::hud::{label, HudInfo};
use super::Overlay;
use egui::{Align2, Color32, Painter, Pos2, Rect};
use mw_hudlayout::{Layer, Stage};
use mw_player::CruiseLimit;
use mw_ui::i18n::{tr, tr_args};

impl Overlay {
    /// 右上角的时刻和联机状态。
    pub(super) fn draw_clock(&self, p: &Painter, screen: Rect, y: f32, stage: &mut Stage) {
        let phase = if self.clock.is_day() {
            "desk.hud.day"
        } else {
            "desk.hud.night"
        };
        let clock = format!("{} {}", self.clock.text(), tr(phase));
        let clock = if self.clock.frozen() {
            tr_args("desk.hud.clock_frozen", &[("clock", &clock)])
        } else {
            clock
        };
        let at = Pos2::new(screen.right() - 12., y);
        let gray = Color32::from_gray(225);
        let r = label(p, at, Align2::RIGHT_TOP, &clock, 14., gray);
        stage.reserve("clock", Layer::Hud, super::stage::to_layout(r));
        self.draw_net_badge(p, screen, r.bottom() + 6.);
    }

    /// 左下角的状态：模式、飞行、疾跑、速度倍率。
    pub(super) fn draw_status(&self, p: &Painter, stage: &mut Stage, info: &HudInfo) {
        let _ = self.draw_dash(p, stage, &info.dash);
        let screen = super::stage::from_layout(stage.screen());
        let mut parts = vec![if info.creative {
            tr("desk.hud.mode_creative")
        } else {
            tr("desk.hud.mode_survival")
        }];
        if info.flying {
            parts.push(tr("desk.hud.flying"));
        }
        if info.sprinting {
            parts.push(tr("desk.hud.sprinting"));
        }
        let starving = info
            .hunger
            .as_ref()
            .is_some_and(|h| h.max > 0 && h.bar == 0);
        if let Some(h) = info.hunger.as_ref().filter(|h| h.max > 0) {
            if h.bar == 0 {
                parts.push(tr("desk.hud.starving"));
            } else if h.bar <= 6 {
                parts.push(tr("desk.hud.hungry_no_sprint"));
            }
            if h.eating > 0.0 {
                parts.push(tr("desk.hud.eating"));
            }
        }
        if (info.speed_scale - 1.).abs() > 1e-3 {
            parts.push(tr_args(
                "desk.hud.speed_scale",
                &[("scale", &info.speed_scale.to_string())],
            ));
        }
        if let Some((speed, auto, limit)) = info.cruise {
            let key = if auto {
                "desk.hud.cruise_auto"
            } else {
                "desk.hud.cruise"
            };
            parts.push(tr_args(key, &[("speed", &format!("{speed:.0}"))]));
            match limit {
                Some(CruiseLimit::Loading) => parts.push(tr("desk.hud.cruise_loading")),
                Some(CruiseLimit::Obstacle) => parts.push(tr("desk.hud.cruise_obstacle")),
                None => {}
            }
        }
        let at = Pos2::new(screen.left() + 12., screen.bottom() - 12.);
        let color = if starving {
            Color32::from_rgb(255, 160, 120)
        } else if info.flying {
            Color32::from_rgb(150, 220, 255)
        } else {
            Color32::from_gray(225)
        };
        let text = parts.join(" · ");
        let (at, anchor) = super::stage::placed(
            p,
            stage,
            "status",
            Layer::Info,
            at,
            Align2::LEFT_BOTTOM,
            &text,
            14.,
        );
        super::hud::label(p, at, anchor, &text, 14., color);
    }
}
