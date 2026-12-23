//! 极小与零尺寸视口下的叠加界面绘制回归测试（防止负宽度矩形 panic）。

use super::{HudInfo, Overlay};
use glam::Vec3;

fn draw_at(o: &Overlay, size: (f32, f32)) {
    let ctx = egui::Context::default();
    let info = HudInfo {
        biome: "",
        pos: Vec3::new(0., 64., 0.),
        yaw: 0.,
        pitch: 0.,
        creative: true,
        flying: false,
        sprinting: false,
        speed: 0.,
        speed_scale: 1.,
        cruise: None,
        loaded: 0,
        meshes: 0,
        notice: Some("提示"),
        build: "test",
        present: "",
        frame_ms: 0.,
        gpu_ms: None,
        vitals: None,
        hunger: None,
        hotbar: None,
        gui_scale: 1.,
        fps_line: Some("60 FPS".into()),
        fps: 60.,
        prompt_hint: None,
        dash: Vec::new(),
        in_lava: false,
        extra: Vec::new(),
    };
    let raw = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(size.0, size.1),
        )),
        ..Default::default()
    };
    let out = ctx.run_ui(raw, |root| o.draw(root.ctx(), &info));
    let _ = ctx.tessellate(out.shapes, 1.0);
}

#[test]
fn tiny_and_zero_viewports_draw_without_panicking() {
    let mut o = Overlay::new(None);
    for size in [(0., 0.), (16., 16.), (320., 200.)] {
        o.chat.close();
        o.debug = false;
        draw_at(&o, size);

        o.chat.open("/ti");
        o.debug = true;
        draw_at(&o, size);
    }
}
