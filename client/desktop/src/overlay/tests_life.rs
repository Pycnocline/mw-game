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

#[test]
fn diet_command_lowers_freely_but_raising_needs_cheats() {
    let (mut o, mut g, mut u) = rig();
    assert!(say(&mut o, &mut g, &mut u, "/diet").contains("轻松"));
    assert!(say(&mut o, &mut g, &mut u, "/diet strict").contains("只能调低"));
    say(&mut o, &mut g, &mut u, "/cheats on");
    assert!(say(&mut o, &mut g, &mut u, "/diet strict").contains("严格"));
    say(&mut o, &mut g, &mut u, "/cheats off");
    assert!(say(&mut o, &mut g, &mut u, "/diet standard").contains("标准"));
    assert!(say(&mut o, &mut g, &mut u, "/diet strict").contains("只能调低"));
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
    };
    let h = HungerView {
        bar: 12,
        max: 20,
        eating: 0.0,
        intensity: Intensity::Standard,
    };
    let without = super::tests::frame_with2(&o, &ctx, Some(v), None);
    let with = super::tests::frame_with2(&o, &ctx, Some(v), Some(h));
    assert!(with > without);
}

#[test]
fn vitals_preserve_legacy_until_world_commit_then_only_store_health_and_air() {
    let root = std::env::temp_dir().join(format!("mw-vitals-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let path = root.join("vitals.txt");
    let backup = root.join("vitals.txt.bak");
    let old = "respawn 17 42 63\r\n11 1234";
    std::fs::write(&path, old).unwrap();
    let overlay = super::Overlay::new(Some(root.clone()));
    let (_, mut game, _) = rig();
    let bed = mw_world::BlockPos::new(3, 25, 9);
    game.bind_bed_respawn(bed);
    overlay.load_vitals(&mut game);
    assert_eq!(game.respawn_bed(), Some(bed));
    assert_eq!(game.vitals_text(), "11 1234");
    game.heal(2);
    assert_eq!(std::fs::read_to_string(&path).unwrap(), old);
    assert!(!backup.exists());
    assert!(overlay.save_vitals(&game).is_empty());
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "13 1234");
    assert_eq!(std::fs::read_to_string(&backup).unwrap(), old);
    game.set_respawn(None);
    game.heal(3);
    overlay.load_vitals(&mut game);
    assert_eq!(game.vitals_text(), "13 1234");
    assert_eq!(game.respawn_override(), None);
    assert!(overlay.save_vitals(&game).is_empty());
    assert_eq!(std::fs::read_to_string(&backup).unwrap(), old);
    let replaced = "respawn none\n5 311";
    std::fs::write(&path, replaced).unwrap();
    overlay.load_vitals(&mut game);
    assert_eq!(game.vitals_text(), "5 311");
    assert!(overlay.save_vitals(&game).is_empty());
    assert_eq!(std::fs::read_to_string(&backup).unwrap(), old);
    assert_eq!(
        std::fs::read_to_string(root.join("vitals.txt.bak.1")).unwrap(),
        replaced
    );
    std::fs::remove_dir_all(root).unwrap();
}
