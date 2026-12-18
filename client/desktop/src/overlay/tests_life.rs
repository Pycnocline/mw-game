//! 生命相关的叠加界面测试：命令、死亡记录、血条与死亡画面。

use super::tests::{frame_with, rig, say};
use glam::Vec3;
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
            at: Vec3::new(i as f32, 70., 0.),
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
    };
    let none = frame_with(&o, &ctx, None);
    let alive = frame_with(&o, &ctx, Some(view(13, 6000, false)));
    let dead = frame_with(&o, &ctx, Some(view(0, 0, true)));
    assert!(alive > none, "生存模式多画生命条和氧气条");
    assert!(dead > 0);
}
