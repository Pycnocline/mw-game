//! 坐在载具上时快捷栏上方的几行字，见 `voxel_app::dash`。
use super::Overlay;
use egui::{Align2, Color32, Painter, Pos2, Rect};
use mw_hudlayout::{Layer, Stage};

/// 每行多高。
const LINE: f32 = 22.;

impl Overlay {
    /// 从下往上排，最后一行贴着快捷栏。返回各行占的地方，从下往上。
    pub(super) fn draw_dash(&self, p: &Painter, stage: &mut Stage, lines: &[String]) -> Vec<Rect> {
        const NAMES: [&str; 3] = ["dash_0", "dash_1", "dash_2"];
        let screen = super::stage::from_layout(stage.screen());
        let up = lines.iter().rev().zip(NAMES).enumerate();
        up.map(|(i, (line, id))| {
            let y = screen.bottom() - 70. - LINE * i as f32;
            let at = (Pos2::new(screen.center().x, y), Align2::CENTER_BOTTOM);
            let (at, anchor) =
                super::stage::placed(p, stage, id, Layer::Info, at.0, at.1, line, 15.);
            super::hud::label(p, at, anchor, line, 15., Color32::WHITE)
        })
        .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{LayerId, Order};
    use mw_hudlayout::Rect as Cell;

    #[test]
    fn the_lines_stay_above_a_tall_hotbar_and_apart() {
        let ctx = egui::Context::default();
        let screen = Rect::from_min_size(Pos2::ZERO, egui::vec2(640., 360.));
        let raw = egui::RawInput {
            screen_rect: Some(screen),
            ..Default::default()
        };
        let hotbar = Cell::new(140., 270., 360., 80.);
        let mut spots = Vec::new();
        let _ = ctx.run_ui(raw, |root| {
            let p = root
                .ctx()
                .layer_painter(LayerId::new(Order::Foreground, "dash".into()));
            let mut stage = Stage::new(Cell::new(0., 0., 640., 360.), 4.);
            stage.reserve("hotbar", Layer::Hud, hotbar);
            let lines = ["提示", "速度", "按键"].map(String::from);
            spots = Overlay::new(None).draw_dash(&p, &mut stage, &lines);
        });
        // 从下往上：按键、速度、提示，谁也不压谁。
        assert!(spots[0].bottom() <= hotbar.y);
        assert!(spots[1].bottom() <= spots[0].top());
        assert!(spots[2].bottom() <= spots[1].top());
    }
}
