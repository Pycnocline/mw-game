//! 生命相关的叠加界面测试：命令、死亡记录、血条与死亡画面。

use super::tests::{frame_with, rig, say};
use mw_play::{DamageSource, Death, VitalsView};

#[test]
fn kill_and_heal_need_cheats_and_follow_the_vitals() {
    let (mut o, mut g, mut u) = rig();
    assert!(say(&mut o, &mut g, &mut u, "/kill").contains("/cheats on"));
    say(&mut o, &mut g, &mut u, "/cheats on");
    g.apply_damage(DamageSource::Turret, 6);
    assert!(say(&mut o, &mut g, &mut u, "/heal 2").contains("2"));
    assert_eq!(g.vitals_view().health, g.vitals_view().max_health - 4);
    say(&mut o, &mut g, &mut u, "/heal");
    assert_eq!(g.vitals_view().health, g.vitals_view().max_health);
    say(&mut o, &mut g, &mut u, "/kill");
    g.frame(&Default::default(), 0.016);
    assert!(g.vitals_view().dead);
    say(&mut o, &mut g, &mut u, "/spawnpoint");
    assert!(g.respawn_override().is_some());
}

#[test]
fn deaths_keep_only_the_last_three_marks() {
    let (mut o, _g, _u) = rig();
    for i in 0..5 {
        o.on_death(&Death {
            at: glam::DVec3::new(f64::from(i), 70., 0.),
            source: DamageSource::Fall,
            relic: None,
        });
    }
    let names: Vec<_> = o.waypoints.list().iter().map(|w| w.name.clone()).collect();
    assert_eq!(names, ["死亡点 3", "死亡点 4", "死亡点 5"]);
    assert!(o.death_cause.as_deref().unwrap().contains("摔死"));
    o.on_respawn();
    assert!(o.death_cause.is_none());
}

#[test]
fn hearts_bubbles_and_death_screen_draw() {
    let (o, _g, _u) = rig();
    let ctx = egui::Context::default();
    let view = |health, air_ms, dead| VitalsView {
        health,
        max_health: 20,
        air_ms,
        max_air_ms: 15000,
        burning: false,
        dead,
        ..VitalsView::default()
    };
    let none = frame_with(&o, &ctx, None);
    let alive = frame_with(&o, &ctx, Some(view(13, 6000, false)));
    let dead = frame_with(&o, &ctx, Some(view(0, 0, true)));
    assert!(alive > none, "生存模式多画生命条和氧气条");
    assert!(dead > 0);
}

#[test]
fn diet_command_shows_unified_standard_and_refuses_changes() {
    use mw_play::Intensity;
    let (mut o, mut g, mut u) = rig();
    let status = say(&mut o, &mut g, &mut u, "/diet");
    assert!(
        status.contains("20/20") && status.contains("5.0"),
        "应显示饱食与饱和: {status}"
    );
    assert!(
        status.contains("营养") && status.contains("多样性"),
        "应显示营养与多样性: {status}"
    );
    say(&mut o, &mut g, &mut u, "/cheats on");
    let strict_reply = say(&mut o, &mut g, &mut u, "/diet strict");
    assert_eq!(g.diet(), Intensity::Standard);
    assert!(
        strict_reply.contains("统一为标准双层饱食"),
        "{strict_reply}"
    );
    let relaxed_reply = say(&mut o, &mut g, &mut u, "/diet relaxed");
    assert_eq!(g.diet(), Intensity::Standard);
    assert!(
        relaxed_reply.contains("统一为标准双层饱食"),
        "{relaxed_reply}"
    );
}

#[test]
fn hunger_bar_draws_more_than_none() {
    use mw_play::{HungerView, Intensity};
    let (o, _g, _u) = rig();
    let ctx = egui::Context::default();
    let v = VitalsView {
        health: 20,
        max_health: 20,
        air_ms: 15000,
        max_air_ms: 15000,
        burning: false,
        dead: false,
        ..VitalsView::default()
    };
    let h = HungerView {
        bar: 12,
        max: 20,
        saturation: 5_000,
        shaking: false,
        eating: 0.0,
        intensity: Intensity::Standard,
    };
    let without = super::tests::frame_with2(&o, &ctx, Some(v), None);
    let with = super::tests::frame_with2(&o, &ctx, Some(v), Some(h));
    assert!(with > without);

    let eating = HungerView { eating: 0.5, ..h };
    let with_eating = super::tests::frame_with2(&o, &ctx, Some(v), Some(eating));
    assert!(with_eating > with, "进食中应额外绘制进度条");
}

#[test]
fn lava_veil_draws_when_head_in_lava() {
    let (o, _g, _u) = rig();
    let ctx = egui::Context::default();
    let mut info = super::hud::HudInfo {
        pos: glam::DVec3::ZERO,
        biome: "",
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
        notice: None,
        build: "",
        present: "",
        frame_ms: 0.,
        gpu_ms: None,
        vitals: None,
        hunger: None,
        hotbar: None,
        gui_scale: 1.,
        fps_line: None,
        fps: 0.,
        prompt_hint: None,
        dash: Vec::new(),
        in_lava: false,
        extra: Vec::new(),
    };
    let count = |info: &super::hud::HudInfo| {
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| o.draw(ui.ctx(), info));
        std::mem::take(&mut out.shapes).len()
    };
    let clear = count(&info);
    info.in_lava = true;
    assert!(count(&info) > clear, "熔岩遮罩应额外绘制全屏橙红层");
}

#[test]
fn gravity_command_switches_feel_behind_cheats() {
    let (mut o, mut g, mut u) = rig();
    assert!(say(&mut o, &mut g, &mut u, "/gravity 32").contains("/cheats on"));
    say(&mut o, &mut g, &mut u, "/cheats on");
    assert!(say(&mut o, &mut g, &mut u, "/gravity").contains("32"));
    assert!(say(&mut o, &mut g, &mut u, "/gravity").contains("20"));
    assert!(say(&mut o, &mut g, &mut u, "/gravity 32").contains("32"));
    assert!(say(&mut o, &mut g, &mut u, "/gravity 20").contains("20"));
}
