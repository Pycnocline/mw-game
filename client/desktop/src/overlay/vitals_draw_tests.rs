use super::vitals_draw::{shake_offset, vitals_rects};
use egui::{Pos2, Rect};
use mw_play::{HungerView, Intensity, VitalsView};

fn vitals() -> VitalsView {
    VitalsView {
        health: 20,
        max_health: 20,
        air_ms: 3000,
        max_air_ms: 10000,
        burning: false,
        dead: false,
        ..VitalsView::default()
    }
}

fn hunger() -> HungerView {
    HungerView {
        bar: 20,
        max: 20,
        saturation: 5_000,
        shaking: false,
        eating: 0.,
        intensity: Intensity::Standard,
    }
}

/// 与桌面真实用的快捷栏同一套算法：`hud::hotbar_rects` 乘界面缩放。
fn hotbar(window: (f32, f32), scale: f32) -> Rect {
    let rects = mw_ui::hud::hotbar_rects((window.0 / scale, window.1 / scale));
    let (a, b) = (rects[0], rects[rects.len() - 1]);
    Rect::from_min_max(
        Pos2::new(a.x * scale, a.y * scale),
        Pos2::new((b.x + b.w) * scale, (a.y + a.h) * scale),
    )
}

#[test]
fn bars_sit_above_the_hotbar_at_every_scale_and_window_size() {
    for window in [(1042., 516.), (1280., 720.), (1920., 1080.), (800., 600.)] {
        for scale in [1., 1.5, 2., 3.] {
            let bar = hotbar(window, scale);
            let r = vitals_rects(bar, scale, 2. * scale, &vitals(), Some(&hunger()));
            let all = [Some(r.hearts), r.hunger, r.eating, r.air];
            for rect in all.into_iter().flatten() {
                assert!(
                    rect.bottom() <= bar.top(),
                    "{window:?} x{scale}: {rect:?} 压到快捷栏 {bar:?}"
                );
                assert!(rect.left() >= bar.left() - 0.5 && rect.right() <= bar.right() + 0.5);
            }
            // 生命在左、饱腹在右，互不重叠；氧气在饱腹正上方一行。
            let (h, f, a) = (r.hearts, r.hunger.unwrap(), r.air.unwrap());
            assert!((h.left() - bar.left()).abs() < 0.5);
            assert!((f.right() - bar.right()).abs() < 0.5);
            assert!(h.right() <= f.left(), "{window:?} x{scale}");
            assert!(a.bottom() <= f.top() && (a.right() - f.right()).abs() < 0.5);
        }
    }
}

#[test]
fn without_hunger_the_air_bar_takes_the_hunger_row() {
    let bar = hotbar((1280., 720.), 2.);
    let r = vitals_rects(bar, 2., 4., &vitals(), None);
    assert!(r.hunger.is_none());
    assert!(r.eating.is_none());
    assert_eq!(r.air.unwrap().top(), r.hearts.top());
}

#[test]
fn air_bar_is_hidden_while_the_lungs_are_full() {
    let mut v = vitals();
    v.air_ms = v.max_air_ms;
    let bar = hotbar((1280., 720.), 1.);
    assert!(vitals_rects(bar, 1., 2., &v, Some(&hunger())).air.is_none());
}

#[test]
fn eating_progress_bar_sits_above_hunger_and_below_air() {
    let bar = hotbar((1280., 720.), 2.);
    let idle = vitals_rects(bar, 2., 4., &vitals(), Some(&hunger()));
    assert!(idle.eating.is_none());

    let mut h = hunger();
    h.eating = 0.5;
    let r = vitals_rects(bar, 2., 4., &vitals(), Some(&h));
    let (food, eat, air) = (r.hunger.unwrap(), r.eating.unwrap(), r.air.unwrap());
    assert!((eat.left() - food.left()).abs() < 0.5);
    assert!((eat.right() - food.right()).abs() < 0.5);
    assert!(eat.bottom() <= food.top());
    assert!(air.bottom() <= eat.top());
}

#[test]
fn drumstick_shake_offset_triggers_for_low_food_and_periodic_bursts() {
    let low: Vec<f32> = (0..20)
        .map(|i| shake_offset(i as f64 * 0.08, 0, 2.0, 6))
        .collect();
    assert!(low.iter().any(|&v| v != 0.0), "低饱食应持续抖动");

    let burst: Vec<f32> = (0..60)
        .map(|i| shake_offset(i as f64 * 0.1, 1, 2.0, 14))
        .collect();
    assert!(burst.iter().any(|&v| v != 0.0), "饱和耗尽周期内应出现抖动");
    assert!(burst.contains(&0.0), "周期之间应保持静止");
}

#[test]
fn armor_bar_hides_at_zero_and_sits_above_hearts_without_overlap() {
    let bar = hotbar((1280., 720.), 2.);
    let bare = vitals_rects(bar, 2., 4., &vitals(), Some(&hunger()));
    assert!(bare.armor.is_none());

    let mut clad = vitals();
    clad.armor = 15;
    clad.air_ms = 3000;
    let r = vitals_rects(bar, 2., 4., &clad, Some(&hunger()));
    let armor = r.armor.expect("有护甲时应显示护甲条");
    assert!((armor.left() - bar.left()).abs() < 0.5);
    assert!(armor.bottom() <= r.hearts.top());
    assert!(armor.bottom() <= bar.top());
    if let Some(air) = r.air {
        assert!(!armor.intersects(air), "护甲条不应与氧气条重叠");
    }
    if let Some(food) = r.hunger {
        assert!(!armor.intersects(food), "护甲条不应与饱腹条重叠");
    }
}
