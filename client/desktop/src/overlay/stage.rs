//! 平视显示的层叠与避让：把 `mw-hudlayout` 接到 egui 的矩形和文字上。
//!
//! 固定位置的元素（快捷栏、生命条）先登记，状态行和提示后请求位置，
//! 这样窗口再窄、元素再多，文字也不会被快捷栏盖住。

use super::hud::HudInfo;
use super::vitals_draw::vitals_rects;
use egui::{Align2, Color32, FontId, Painter, Pos2, Rect};
use mw_hudlayout::{Layer, Rect as LRect, Shift, Stage};

pub(super) fn to_layout(r: Rect) -> LRect {
    LRect::new(r.min.x, r.min.y, r.width(), r.height())
}

pub(super) fn from_layout(r: LRect) -> Rect {
    Rect::from_min_size(Pos2::new(r.x, r.y), egui::vec2(r.w, r.h))
}

/// 准星在屏幕中心的预留半宽（像素）。实际准星 ±8，额外留出间距避免贴边。
pub(super) const CROSSHAIR_HALF: f32 = 16.;

/// 准星中心占位矩形（世界层，供信息层与提示层避让）。
pub(super) fn crosshair_rect(screen: Rect) -> Rect {
    Rect::from_center_size(
        screen.center(),
        egui::vec2(CROSSHAIR_HALF * 2., CROSSHAIR_HALF * 2.),
    )
}

/// 本帧已经占住位置的常驻元素：准星、快捷栏，以及生存模式的各条。
pub(super) fn hud_stage(screen: Rect, hotbar: Rect, info: &HudInfo) -> Stage {
    let mut stage = Stage::new(to_layout(screen), 4.);
    stage.reserve("crosshair", Layer::World, to_layout(crosshair_rect(screen)));
    stage.reserve("hotbar", Layer::Hud, to_layout(hotbar));
    if let Some(v) = info.vitals.as_ref().filter(|v| !v.dead) {
        let scale = info.gui_scale.max(0.5);
        // 按名义尺寸预留：实际图标对齐到整像素后只会更小。
        let art = mw_ui::hud::ART * scale;
        let r = vitals_rects(hotbar, scale, art, v, info.hunger.as_ref());
        stage.reserve("hearts", Layer::Hud, to_layout(r.hearts));
        for (id, rect) in [("armor", r.armor), ("hunger", r.hunger), ("air", r.air)] {
            if let Some(rect) = rect {
                stage.reserve(id, Layer::Hud, to_layout(rect));
            }
        }
    }
    stage
}

/// 给一块文字找不被快捷栏和各条盖住的位置，往上挪。
pub(super) fn place_up(stage: &mut Stage, id: &'static str, layer: Layer, want: Rect) -> Rect {
    from_layout(stage.place(id, layer, to_layout(want), Shift::Up))
}

/// 量出文字（含底板）的大小，请求一个不被快捷栏等盖住的位置，往上挪。返回新的锚点位置。
#[allow(clippy::too_many_arguments)]
pub(super) fn placed(
    p: &Painter,
    stage: &mut Stage,
    id: &'static str,
    layer: Layer,
    at: Pos2,
    anchor: Align2,
    text: &str,
    size: f32,
) -> (Pos2, Align2) {
    placed_dir(p, stage, (id, layer, Shift::Up), (at, anchor), text, size)
}

/// 同 [`placed`]，可指定往哪边挪。`who` 是（登记名、层级、避让方向）。
pub(super) fn placed_dir(
    p: &Painter,
    stage: &mut Stage,
    who: (&'static str, Layer, Shift),
    place: (Pos2, Align2),
    text: &str,
    size: f32,
) -> (Pos2, Align2) {
    let (id, layer, dir) = who;
    let size = p
        .layout_no_wrap(text.to_string(), FontId::proportional(size), Color32::WHITE)
        .size();
    let want = place
        .1
        .anchor_size(place.0, size)
        .expand2(super::goal::LABEL_PAD);
    let r =
        from_layout(stage.place(id, layer, to_layout(want), dir)).shrink2(super::goal::LABEL_PAD);
    (r.min, Align2::LEFT_TOP)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::overlay::goal::{draw_goal_card, LABEL_PAD};

    fn entry(stage: &Stage, id: &str) -> Rect {
        from_layout(
            stage
                .entries()
                .iter()
                .find(|e| e.id == id)
                .unwrap_or_else(|| panic!("missing stage entry: {id}"))
                .rect,
        )
    }

    fn base_info() -> HudInfo<'static> {
        HudInfo {
            pos: glam::DVec3::ZERO,
            biome: "平原",
            yaw: 0.,
            pitch: 0.,
            creative: false,
            flying: false,
            sprinting: false,
            speed: 0.,
            speed_scale: 1.,
            cruise: None,
            loaded: 0,
            meshes: 0,
            notice: Some("已保存"),
            build: "t",
            present: "",
            frame_ms: 0.,
            gpu_ms: None,
            vitals: Some(mw_play::VitalsView {
                health: 20,
                max_health: 20,
                armor: 0,
                armor_toughness: 0,
                knockback_resistance_permille: 0,
                air_ms: 15_000,
                max_air_ms: 15_000,
                burning: false,
                dead: false,
            }),
            hunger: Some(mw_play::HungerView {
                bar: 20,
                max: 20,
                saturation: 5_000,
                shaking: false,
                eating: 0.,
                intensity: mw_play::Intensity::Standard,
            }),
            hotbar: None,
            gui_scale: 1.,
            fps_line: Some("60 FPS".into()),
            fps: 60.,
            prompt_hint: Some("E 背包 · Q 丢弃 · 空格 跳跃 · Esc 菜单".into()),
            dash: Vec::new(),
            in_lava: false,
            extra: Vec::new(),
        }
    }

    #[test]
    fn status_text_dodges_a_wide_hotbar() {
        let screen = Rect::from_min_size(Pos2::ZERO, egui::vec2(400., 300.));
        let hotbar = Rect::from_min_size(Pos2::new(20., 250.), egui::vec2(360., 40.));
        let mut stage = Stage::new(to_layout(screen), 4.);
        stage.reserve("hotbar", Layer::Hud, to_layout(hotbar));
        let want = Rect::from_min_size(Pos2::new(12., 270.), egui::vec2(100., 18.));
        let got = place_up(&mut stage, "status", Layer::Info, want);
        assert!(!got.intersects(hotbar));
        assert_eq!(got.min.x, 12.);
    }

    #[test]
    fn goal_and_trial_avoid_crosshair_minimap_and_hints_on_desktop_and_phone() {
        let ctx = egui::Context::default();
        let long_goal = "按住左键砍树。打开背包（按键见右下角）把原木合成木板，4 块木板做工作台，拿在手里右键摆下。右侧列表点物品能查配方。";
        let long_trial = "附加说明：场景已就绪。\n走向载具并空手右键核心驾驶，按键提示在屏幕下方，飞机在右侧跑道。";
        for (w, h) in [
            (1280., 800.),
            (960., 540.),
            (844., 390.),
            (800., 480.),
            (640., 360.),
        ] {
            for (title, body, ids, max_w) in [
                (
                    "开局目标 1/10",
                    long_goal,
                    ("goal_title", "goal_body"),
                    400.,
                ),
                (
                    "试玩 · 载具",
                    long_trial,
                    ("trial_title", "trial_body"),
                    360.,
                ),
            ] {
                let screen = Rect::from_min_size(Pos2::ZERO, egui::vec2(w, h));
                let raw = egui::RawInput {
                    screen_rect: Some(screen),
                    ..Default::default()
                };
                let _ = ctx.run_ui(raw, |root| {
                    let p = root
                        .ctx()
                        .layer_painter(egui::LayerId::new(egui::Order::Foreground, "test".into()));
                    let info = base_info();
                    let slot = mw_ui::hud::HOTBAR_SLOT;
                    let hotbar = Rect::from_min_size(
                        Pos2::new(screen.center().x - 4.5 * slot, screen.bottom() - slot - 8.),
                        egui::vec2(9. * slot, slot),
                    );
                    let mut stage = hud_stage(screen, hotbar, &info);
                    let side = super::super::map_draw::mini_side(h);
                    let mini = Rect::from_min_size(
                        Pos2::new(screen.right() - side - 12., 12.),
                        egui::vec2(side, side),
                    )
                    .expand(3.);
                    stage.reserve("minimap", Layer::Hud, to_layout(mini));
                    let fps = Rect::from_min_size(Pos2::new(12., 12.), egui::vec2(60., 18.))
                        .expand2(LABEL_PAD);
                    stage.reserve("fps", Layer::Hud, to_layout(fps));
                    let (title_r, body_r) =
                        draw_goal_card(&p, &mut stage, ids, title, body, max_w).unwrap();
                    let hint = info.prompt_hint.as_deref().unwrap();
                    let _ = placed(
                        &p,
                        &mut stage,
                        "prompt_hint",
                        Layer::Info,
                        Pos2::new(screen.right() - 12., screen.bottom() - 12.),
                        Align2::RIGHT_BOTTOM,
                        hint,
                        13.,
                    );
                    let notice = info.notice.unwrap();
                    let _ = placed(
                        &p,
                        &mut stage,
                        "notice",
                        Layer::Toast,
                        Pos2::new(screen.center().x, screen.bottom() - 100.),
                        Align2::CENTER_BOTTOM,
                        notice,
                        17.,
                    );
                    let cross = entry(&stage, "crosshair");
                    let hint_r = entry(&stage, "prompt_hint");
                    let notice_r = entry(&stage, "notice");
                    for (name, a, other, b) in [
                        (ids.0, title_r, "crosshair", cross),
                        (ids.1, body_r, "crosshair", cross),
                        (ids.0, title_r, "minimap", mini),
                        (ids.1, body_r, "minimap", mini),
                        (ids.0, title_r, "fps", fps),
                        (ids.0, title_r, ids.1, body_r),
                        ("prompt_hint", hint_r, ids.0, title_r),
                        ("prompt_hint", hint_r, ids.1, body_r),
                        ("prompt_hint", hint_r, "hotbar", hotbar),
                        ("prompt_hint", hint_r, "crosshair", cross),
                        ("notice", notice_r, ids.0, title_r),
                        ("notice", notice_r, ids.1, body_r),
                        ("notice", notice_r, "prompt_hint", hint_r),
                    ] {
                        assert!(
                            !a.intersects(b),
                            "{w}x{h}: {name} {a:?} overlaps {other} {b:?}"
                        );
                    }
                });
            }
        }
    }
}
