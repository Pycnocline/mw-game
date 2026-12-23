//! 重力对比开关：旧手感的数值和跳跃轨迹与改统一重力之前一致，换回来就是现行默认。

use glam::Vec3;
use mw_player::CellVec;
use mw_player::{Body, Medium, MoveInput, PlayerConfig, VoxelView};

const DT: f32 = 1.0 / 120.0;

struct Floor;

impl VoxelView for Floor {
    fn medium(&self, p: CellVec) -> Medium {
        if p.y < 0 {
            Medium::Solid
        } else {
            Medium::Air
        }
    }
}

/// 跑一次原地或助跑起跳，返回（最高点，滞空秒数，水平距离）。
fn jump(c: &PlayerConfig, forward: f32) -> (f32, f32, f32) {
    let mut body = Body::new(Vec3::new(0.5, 0.0, 0.5), c);
    let walk = MoveInput {
        forward,
        ..MoveInput::default()
    };
    for _ in 0..240 {
        body.step(&Floor, c, 0.0, &walk, DT);
    }
    let start = body.pos;
    let (mut top, mut ticks) = (0.0_f32, 0);
    let mut press = MoveInput { jump: true, ..walk };
    loop {
        body.step(&Floor, c, 0.0, &press, DT);
        press.jump = false;
        ticks += 1;
        top = top.max(body.pos.y as f32);
        if body.on_ground || ticks > 600 {
            break;
        }
    }
    let gone = body.pos - start;
    (top, ticks as f32 * DT, gone.x.hypot(gone.z) as f32)
}

#[test]
fn old_feel_restores_previous_values_and_switches_back() {
    let now = PlayerConfig::default();
    let mut c = now.clone();
    c.speed_scale = 2.0;
    assert!(!c.old_gravity());
    c.set_old_gravity(true);
    assert!(c.old_gravity());
    assert_eq!((c.gravity, c.jump_speed, c.drive_grip), (32.0, 9.0, 1.6));
    assert_eq!(c.player_material.static_friction, 0.90);
    assert_eq!(c.player_material.kinetic_friction, 0.75);
    assert_eq!(c.speed_scale, 2.0);
    c.set_old_gravity(false);
    assert_eq!(c.gravity, now.gravity);
    assert_eq!(c.jump_speed, now.jump_speed);
    assert_eq!(c.drive_grip, now.drive_grip);
    assert_eq!(c.player_material, now.player_material);
}

#[test]
fn both_feels_reach_the_same_height_but_old_one_lands_sooner() {
    let now = PlayerConfig::default();
    let mut old = now.clone();
    old.set_old_gravity(true);
    let (top_now, air_now, far_now) = jump(&now, 1.0);
    let (top_old, air_old, far_old) = jump(&old, 1.0);
    println!("20: 高 {top_now:.3} 滞空 {air_now:.3} 远 {far_now:.3}");
    println!("32: 高 {top_old:.3} 滞空 {air_old:.3} 远 {far_old:.3}");
    assert!((top_now - top_old).abs() < 0.05);
    assert!((air_old / air_now - (20.0_f32 / 32.0).sqrt()).abs() < 0.03);
    assert!(far_old < far_now);
}
