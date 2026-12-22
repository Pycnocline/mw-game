//! 界面网格沿用的测试：每一帧都与从头计算的结果核对。
use super::*;
use egui::{pos2, vec2, Align2, Color32, FontId, LayerId, Rect};

struct Rig {
    ctx: egui::Context,
    cache: HudCache,
}

impl Rig {
    /// 画一帧；返回网格是否重做，并核对沿用的网格与重新计算的完全相同。
    fn frame(&mut self, ppp: f32, draw: impl Fn(&egui::Painter)) -> bool {
        let mut raw = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(pos2(0., 0.), vec2(400., 300.))),
            ..Default::default()
        };
        raw.viewports
            .entry(raw.viewport_id)
            .or_default()
            .native_pixels_per_point = Some(ppp);
        let out = self
            .ctx
            .run_ui(raw, |ui| draw(&ui.ctx().layer_painter(LayerId::debug())));
        let want = self.ctx.tessellate(out.shapes.clone(), ppp);
        let redone = self.cache.update(&self.ctx, out.shapes, ppp, [400, 300]);
        assert_eq!(merged(&want), merged(&self.cache.paint));
        redone
    }
}

/// 分段会在段边界多切一刀。把裁剪框和贴图相同的相邻网格接起来，才好和一次算完的比。
fn merged(list: &[ClippedPrimitive]) -> Vec<(Rect, egui::Mesh)> {
    let mut out: Vec<(Rect, egui::Mesh)> = Vec::new();
    for p in list {
        let egui::epaint::Primitive::Mesh(mesh) = &p.primitive else {
            panic!("只画了网格");
        };
        match out.last_mut() {
            Some((clip, last)) if *clip == p.clip_rect && last.texture_id == mesh.texture_id => {
                last.append_ref(mesh)
            }
            _ => out.push((p.clip_rect, mesh.clone())),
        }
    }
    out
}

fn panel(p: &egui::Painter, text: &str, w: f32) {
    p.rect_filled(
        Rect::from_min_size(pos2(5., 5.), vec2(w, 20.)),
        3.,
        Color32::RED,
    );
    p.circle_filled(pos2(50., 80.), 9., Color32::GREEN);
    let font = FontId::proportional(14.);
    p.text(pos2(10., 40.), Align2::LEFT_TOP, text, font, Color32::WHITE);
}

#[test]
fn identical_frames_reuse_the_mesh_and_any_difference_redoes_it() {
    let mut r = Rig {
        ctx: egui::Context::default(),
        cache: HudCache::default(),
    };
    assert!(r.frame(1., |p| panel(p, "12:00", 60.)));
    r.frame(1., |p| panel(p, "12:00", 60.));
    assert!(!r.frame(1., |p| panel(p, "12:00", 60.)));
    assert!(r.frame(1., |p| panel(p, "12:01", 60.)), "文字变了");
    assert!(r.frame(1., |p| panel(p, "12:01", 61.)), "矩形变了");
    assert!(r.frame(2., |p| panel(p, "12:01", 61.)), "像素密度变了");
    assert!(r.frame(2., |_| {}), "图形没了");
}

#[test]
fn a_change_in_one_segment_keeps_the_meshes_of_the_others() {
    let mut r = Rig {
        ctx: egui::Context::default(),
        cache: HudCache::default(),
    };
    let row = |p: &egui::Painter, n: usize, moved: usize| {
        for i in 0..n {
            let y = if i == moved { 9. } else { 5. };
            let at = Rect::from_min_size(pos2(i as f32 * 3., y), vec2(2., 2.));
            p.rect_filled(at, 0., Color32::RED);
        }
    };
    let n = SEGMENT * 3;
    let address = |r: &Rig, i: usize| match &r.cache.paint[i].primitive {
        egui::epaint::Primitive::Mesh(m) => m.vertices.as_ptr(),
        _ => panic!("只画了网格"),
    };
    r.frame(1., |p| row(p, n, n));
    assert_eq!(r.cache.counts, [1, 1, 1]);
    let before = [0, 1, 2].map(|i| address(&r, i));
    assert!(r.frame(1., |p| row(p, n, SEGMENT + 1)));
    assert_eq!(address(&r, 0), before[0], "前一段原样沿用");
    assert_eq!(address(&r, 2), before[2], "后一段原样沿用");
    // 变短、变长、缩到空再回来，每一步 `frame` 都核对与重新计算的相同。
    for n in [n - 1, SEGMENT * 2, SEGMENT * 2 + 5, 1, n] {
        r.cache.rest = 0;
        assert!(r.frame(1., |p| row(p, n, n)));
        if r.cache.rest > 0 {
            // 变得太多会歇几帧，这里只关心分段拼接，直接跳过等待。
            r.cache.rest = 0;
            assert!(r.frame(1., |p| row(p, n, n)));
        }
        assert!(!r.frame(1., |p| row(p, n, n)));
    }
    assert!(r.frame(1., |_| {}));
    assert!(r.frame(1., |p| row(p, n, n)));
}

#[test]
fn an_image_redrawn_every_frame_still_reuses_the_mesh() {
    let mut r = Rig {
        ctx: egui::Context::default(),
        cache: HudCache::default(),
    };
    let image = |p: &egui::Painter, x: f32| {
        let uv = Rect::from_min_max(pos2(0., 0.), pos2(1., 1.));
        let at = Rect::from_min_size(pos2(x, 5.), vec2(64., 64.));
        p.image(egui::TextureId::User(7), at, uv, Color32::WHITE);
    };
    assert!(r.frame(1., |p| image(p, 5.)));
    r.frame(1., |p| image(p, 5.));
    assert!(!r.frame(1., |p| image(p, 5.)));
    assert!(r.frame(1., |p| image(p, 6.)), "图片挪了");
}

#[test]
fn a_grown_font_atlas_redoes_unchanged_text() {
    let mut r = Rig {
        ctx: egui::Context::default(),
        cache: HudCache::default(),
    };
    let size = |r: &Rig| r.ctx.fonts(|f| f.font_image_size());
    for _ in 0..3 {
        r.frame(1., |p| panel(p, "abc", 60.));
    }
    let before = size(&r);
    // 只排版不画出来：图形不变，图集却长大。
    let redone = r.frame(1., |p| {
        panel(p, "abc", 60.);
        for px in 40..140 {
            let font = FontId::proportional(px as f32);
            let _ = p.layout_no_wrap("ABCDEFGHWM".into(), font, Color32::WHITE);
        }
    });
    assert_ne!(size(&r), before, "测试要让图集真的长大");
    assert!(redone);
}

fn rig() -> Rig {
    Rig {
        ctx: egui::Context::default(),
        cache: HudCache::default(),
    }
}

/// 先稳定画 `a`，再画 `b`：必须发现变化。`frame` 会核对结果与从头计算的相同。
fn change_is_seen(a: impl Fn(&egui::Painter), b: impl Fn(&egui::Painter), what: &str) {
    let mut r = rig();
    for _ in 0..2 {
        r.frame(1., &a);
    }
    assert!(!r.frame(1., &a), "{what}：不变时应当沿用");
    assert!(r.frame(1., &b), "{what}：变了要重做");
}

#[test]
fn clip_text_position_and_colour_changes_are_seen() {
    let at = Rect::from_min_size(pos2(5., 5.), vec2(80., 30.));
    let clipped = |p: &egui::Painter, w: f32| {
        let clip = Rect::from_min_size(pos2(0., 0.), vec2(w, 100.));
        p.with_clip_rect(clip).rect_filled(at, 0., Color32::RED);
    };
    change_is_seen(|p| clipped(p, 50.), |p| clipped(p, 51.), "裁剪框");

    let text = |p: &egui::Painter, x: f32, tint: Color32, opacity: f32| {
        let font = FontId::proportional(14.);
        let galley = p.layout_no_wrap("同一份排版".into(), font, Color32::WHITE);
        let mut shape = egui::epaint::TextShape::new(pos2(x, 9.), galley, Color32::WHITE)
            .with_override_text_color(tint);
        shape.opacity_factor = opacity;
        p.add(shape);
    };
    let (red, blue) = (Color32::RED, Color32::BLUE);
    let base = |p: &egui::Painter| text(p, 5., red, 1.);
    change_is_seen(base, |p| text(p, 6., red, 1.), "文字位置");
    change_is_seen(base, |p| text(p, 5., blue, 1.), "文字颜色");
    change_is_seen(base, |p| text(p, 5., red, 0.5), "文字透明度");
}

#[test]
fn target_size_density_and_callbacks_are_never_reused() {
    let ctx = egui::Context::default();
    let mut cache = HudCache::default();
    let _ = ctx.run_ui(egui::RawInput::default(), |_| {});
    let shape = |s: Shape| {
        vec![ClippedShape {
            clip_rect: Rect::EVERYTHING,
            shape: s,
        }]
    };
    let at = Rect::from_min_size(pos2(5., 5.), vec2(8., 8.));
    let block = || shape(Shape::rect_filled(at, 0., Color32::RED));
    assert!(cache.update(&ctx, block(), 1., [400, 300]));
    assert!(!cache.update(&ctx, block(), 1., [400, 300]));
    assert!(cache.update(&ctx, block(), 1., [401, 300]), "目标大小");
    assert!(cache.update(&ctx, block(), 1.5, [401, 300]), "像素密度");
    let call = egui::PaintCallback {
        rect: at,
        callback: Arc::new(()),
    };
    for _ in 0..3 {
        let list = shape(Shape::Callback(call.clone()));
        assert!(cache.update(&ctx, list, 1., [400, 300]), "回调每帧都要走");
    }
}

#[test]
fn a_busy_screen_stops_comparing_and_reuse_returns_once_it_calms() {
    let mut r = rig();
    let n = SEGMENT * 4;
    let grid = |p: &egui::Painter, x: f32| {
        for i in 0..n {
            let at = Rect::from_min_size(pos2(x + i as f32, 5.), vec2(2., 2.));
            p.rect_filled(at, 0., Color32::RED);
        }
    };
    r.frame(1., |p| grid(p, 0.));
    r.frame(1., |p| grid(p, 1.));
    assert_eq!(r.cache.rest, REST, "全都变了就先不比");
    assert_eq!(r.cache.paint.len(), 1, "整帧直接重做，不分段");
    r.frame(1., |p| grid(p, 2.));
    assert_eq!(r.cache.rest, REST - 1);
    let late = (0..REST + 2)
        .filter(|_| r.frame(1., |p| grid(p, 2.)))
        .count();
    assert!(late <= REST as usize, "静下来后要恢复沿用");
    assert!(!r.frame(1., |p| grid(p, 2.)));
}
