//! F5 视角和 F3 组合键的叠加界面测试。

use super::tests::rig;
use super::Overlay;
use mw_player::ViewMode;
use winit::keyboard::KeyCode as Key;

fn tap(o: &mut super::Overlay, k: Key) {
    o.key(k, None, false, true);
    o.key_up(k);
}

#[test]
fn f5_cycles_the_view() {
    let (mut o, _g, _u) = rig();
    assert_eq!(o.view, ViewMode::First);
    tap(&mut o, Key::F5);
    assert_eq!(o.view, ViewMode::Back);
    tap(&mut o, Key::F5);
    assert_eq!(o.view, ViewMode::Front);
    tap(&mut o, Key::F5);
    assert_eq!(o.view, ViewMode::First);
}

#[test]
fn f3_alone_toggles_on_release() {
    let (mut o, _g, _u) = rig();
    o.key(Key::F3, None, false, true);
    assert!(!o.debug, "按下时还不开关，松开才算");
    o.key_up(Key::F3);
    assert!(o.debug);
    tap(&mut o, Key::F3);
    assert!(!o.debug);
}

#[test]
fn f3_combos_do_not_toggle_the_panel() {
    let (mut o, _g, _u) = rig();
    o.key(Key::F3, None, false, true);
    o.key(Key::KeyG, None, false, true);
    o.key(Key::KeyB, None, false, true);
    o.key(Key::F6, None, false, true);
    o.key_up(Key::F3);
    assert!(!o.debug);
    assert!(o.show_chunks && o.show_hitbox && o.debug_brief);
    assert!(!o.probe_panel, "F3+F6 不再开探针面板");
}

#[test]
fn g_and_b_do_nothing_without_f3() {
    let (mut o, _g, _u) = rig();
    o.key(Key::KeyG, None, false, true);
    o.key(Key::KeyB, None, false, true);
    assert!(!o.show_chunks && !o.show_hitbox);
}

#[test]
fn held_f3_repeat_does_not_restart_the_combo() {
    let (mut o, _g, _u) = rig();
    o.key(Key::F3, None, false, true);
    o.key(Key::KeyG, None, false, true);
    o.key(Key::F3, None, true, true);
    o.key_up(Key::F3);
    assert!(!o.debug);
}

#[test]
fn input_focus_follows_the_topmost_open_layer() {
    let (mut o, _g, _u) = rig();
    assert!(!o.focus(false).captured());
    assert!(o.focus(true).owned_by("ui"));
    o.map.open = true;
    assert!(o.focus(false).owned_by("map"));
    assert!(o.focus(true).owned_by("ui"), "同层后登记的物品界面在上");
}

#[test]
fn probe_panel_draws_hint_without_probe() {
    let o = Overlay::new(None);
    let ctx = egui::Context::default();
    let _ = ctx.run_ui(Default::default(), |root| {
        let ctx = root.ctx();
        let p = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, "t".into()));
        o.draw_probe(&p, ctx.content_rect());
    });
}
