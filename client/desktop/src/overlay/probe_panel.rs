//! F6 开发者探针面板：帧时间曲线、分段耗时、线程 CPU、GPU 耗时和硬件信息。
//!
//! 数据来自 `crate::probe::panel`，没开探针时只提示怎么开启。

use super::{hud::label, Overlay};
use crate::probe::PanelData;
use egui::{Align2, Color32, Painter, Pos2, Rect, Stroke};
use mw_ui::i18n::{tr, tr_args};

const WIDTH: f32 = 360.;
const GRAPH_H: f32 = 70.;
/// 曲线纵轴上限，毫秒；超过的帧顶到边上。
const GRAPH_MAX_MS: f32 = 50.;

fn level_color(ms: f32) -> Color32 {
    if ms <= 17. {
        Color32::from_rgb(110, 220, 120)
    } else if ms <= 34. {
        Color32::from_rgb(240, 200, 80)
    } else {
        Color32::from_rgb(240, 100, 90)
    }
}

impl Overlay {
    pub(super) fn draw_probe(&self, p: &Painter, screen: Rect) {
        let x = screen.right() - 12. - WIDTH;
        let Some(d) = crate::probe::panel() else {
            let at = Pos2::new(screen.right() - 12., 250.);
            let text = tr("desk.probe.off");
            label(
                p,
                at,
                Align2::RIGHT_TOP,
                &text,
                14.,
                Color32::from_rgb(255, 210, 140),
            );
            return;
        };
        let mut y = 250.;
        let s = &d.stats;
        let head = tr_args(
            "desk.probe.head",
            &[
                ("fps", &format!("{:.0}", s.fps)),
                ("low", &format!("{:.0}", s.low1_fps)),
                ("p50", &format!("{:.1}", s.p50_ms)),
                ("p99", &format!("{:.1}", s.p99_ms)),
                ("max", &format!("{:.1}", s.max_ms)),
            ],
        );
        y = label(
            p,
            Pos2::new(x, y),
            Align2::LEFT_TOP,
            &head,
            13.,
            Color32::WHITE,
        )
        .bottom()
            + 6.;
        y = graph(p, Pos2::new(x, y), &d) + 8.;
        if let Some(g) = d.gpu_ms {
            let t = tr_args("desk.probe.gpu", &[("ms", &format!("{g:.2}"))]);
            y = label(
                p,
                Pos2::new(x, y),
                Align2::LEFT_TOP,
                &t,
                13.,
                Color32::from_rgb(170, 210, 255),
            )
            .bottom()
                + 4.;
        }
        if let Some(parts) = d.gpu_parts {
            let [shadow, opaque, sky, translucent, shafts, post] =
                parts.map(|ms| format!("{ms:.2}"));
            let t = tr_args(
                "desk.probe.gpu_parts",
                &[
                    ("shadow", &shadow),
                    ("opaque", &opaque),
                    ("sky", &sky),
                    ("translucent", &translucent),
                    ("shafts", &shafts),
                    ("post", &post),
                ],
            );
            y = label(
                p,
                Pos2::new(x, y),
                Align2::LEFT_TOP,
                &t,
                13.,
                Color32::from_rgb(170, 210, 255),
            )
            .bottom()
                + 4.;
        }
        for r in d.spans.iter().take(6) {
            let t = tr_args(
                "desk.probe.span",
                &[
                    ("name", &format!("{:<8}", r.name)),
                    ("avg", &format!("{:5.2}", r.avg_ms)),
                    ("share", &format!("{:3.0}", r.share * 100.)),
                    ("max", &format!("{:.1}", r.max_ms)),
                ],
            );
            y = label(
                p,
                Pos2::new(x, y),
                Align2::LEFT_TOP,
                &t,
                13.,
                Color32::from_gray(230),
            )
            .bottom()
                + 3.;
        }
        y += 4.;
        for t in d.threads.iter().take(6) {
            let line = tr_args(
                "desk.probe.thread",
                &[
                    ("name", &format!("{:<16}", t.name)),
                    ("cpu", &format!("{:5.1}", t.cpu_percent)),
                ],
            );
            y = label(
                p,
                Pos2::new(x, y),
                Align2::LEFT_TOP,
                &line,
                13.,
                Color32::from_gray(210),
            )
            .bottom()
                + 3.;
        }
        y += 4.;
        for l in &d.hardware {
            y = label(
                p,
                Pos2::new(x, y),
                Align2::LEFT_TOP,
                l,
                12.,
                Color32::from_gray(180),
            )
            .bottom()
                + 3.;
        }
    }
}

/// 帧时间曲线，返回底边的纵坐标。16.7 与 33.3 毫秒各画一条参考线。
fn graph(p: &Painter, at: Pos2, d: &PanelData) -> f32 {
    let rect = Rect::from_min_size(at, egui::vec2(WIDTH, GRAPH_H));
    p.rect_filled(rect, 3., Color32::from_black_alpha(150));
    let y_of = |ms: f32| rect.bottom() - (ms.min(GRAPH_MAX_MS) / GRAPH_MAX_MS) * GRAPH_H;
    for ms in [16.7, 33.3] {
        let y = y_of(ms);
        p.line_segment(
            [Pos2::new(rect.left(), y), Pos2::new(rect.right(), y)],
            Stroke::new(1.0_f32, Color32::from_white_alpha(40)),
        );
    }
    let n = d.frame_ms.len();
    if n > 1 {
        let step = WIDTH / (n - 1) as f32;
        for (i, w) in d.frame_ms.windows(2).enumerate() {
            let (a, b) = (
                Pos2::new(rect.left() + i as f32 * step, y_of(w[0])),
                Pos2::new(rect.left() + (i + 1) as f32 * step, y_of(w[1])),
            );
            p.line_segment([a, b], Stroke::new(1.5_f32, level_color(w[1])));
        }
    }
    rect.bottom()
}
