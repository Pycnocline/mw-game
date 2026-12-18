use glam::{Vec2, Vec3};
use mw_player::testing::GridView;
use mw_player::{Body, FrameInput, MoveInput, Player, PlayerConfig};

const FRAME: f32 = 1.0 / 60.0;

fn tap_space(p: &mut Player, w: &GridView, gap_frames: u32) {
    let down = FrameInput {
        movement: MoveInput {
            jump: true,
            ..Default::default()
        },
        ..Default::default()
    };
    p.update(w, &down, FRAME);
    for _ in 0..gap_frames {
        p.update(w, &FrameInput::default(), FRAME);
    }
}

fn creative(w: &GridView) -> Player {
    let mut p = Player::new(Vec3::new(0.5, 0.0, 0.5), PlayerConfig::default());
    p.body.can_fly = true;
    for _ in 0..30 {
        p.update(w, &FrameInput::default(), FRAME);
    }
    p
}

#[test]
fn double_tap_space_toggles_flight() {
    let w = GridView::flat();
    let mut p = creative(&w);
    tap_space(&mut p, &w, 5);
    assert!(!p.body.flying);
    tap_space(&mut p, &w, 5);
    assert!(p.body.flying);
    tap_space(&mut p, &w, 5);
    tap_space(&mut p, &w, 5);
    assert!(!p.body.flying);
}

#[test]
fn slow_taps_do_not_toggle() {
    let w = GridView::flat();
    let mut p = creative(&w);
    tap_space(&mut p, &w, 40);
    tap_space(&mut p, &w, 40);
    assert!(!p.body.flying);
}

#[test]
fn survival_cannot_fly() {
    let w = GridView::flat();
    let mut p = Player::new(Vec3::new(0.5, 0.0, 0.5), PlayerConfig::default());
    for _ in 0..30 {
        p.update(&w, &FrameInput::default(), FRAME);
    }
    tap_space(&mut p, &w, 5);
    tap_space(&mut p, &w, 5);
    assert!(!p.body.flying);
}

#[test]
fn flight_ignores_gravity_and_rises_and_descends() {
    let (w, c) = (GridView::flat(), PlayerConfig::default());
    let mut b = Body::new(Vec3::new(0.5, 20.0, 0.5), &c);
    b.can_fly = true;
    b.flying = true;
    let idle = MoveInput::default();
    for _ in 0..240 {
        b.step(&w, &c, 0.0, &idle, 1.0 / 120.0);
    }
    assert!((b.pos.y - 20.0).abs() < 0.01, "hovers: {}", b.pos.y);
    let up = MoveInput {
        jump: true,
        ..Default::default()
    };
    for _ in 0..120 {
        b.step(&w, &c, 0.0, &up, 1.0 / 120.0);
    }
    assert!(b.pos.y > 25.0, "rises: {}", b.pos.y);
    let down = MoveInput {
        sneak: true,
        ..Default::default()
    };
    for _ in 0..1200 {
        b.step(&w, &c, 0.0, &down, 1.0 / 120.0);
    }
    assert!(b.on_ground && !b.flying, "lands and stops flying");
}

#[test]
fn flying_sprint_is_faster() {
    let (w, c) = (GridView::flat(), PlayerConfig::default());
    let mut b = Body::new(Vec3::new(0.5, 10.0, 0.5), &c);
    b.can_fly = true;
    b.flying = true;
    let mut m = MoveInput {
        forward: 1.0,
        ..Default::default()
    };
    for _ in 0..240 {
        b.step(&w, &c, 0.0, &m, 1.0 / 120.0);
    }
    assert!((Vec2::new(b.vel.x, b.vel.z).length() - c.fly_speed).abs() < 0.05);
    m.sprint = true;
    for _ in 0..240 {
        b.step(&w, &c, 0.0, &m, 1.0 / 120.0);
    }
    assert!((Vec2::new(b.vel.x, b.vel.z).length() - c.fly_sprint_speed).abs() < 0.05);
}

#[test]
fn losing_permission_drops_the_player() {
    let (w, c) = (GridView::flat(), PlayerConfig::default());
    let mut b = Body::new(Vec3::new(0.5, 10.0, 0.5), &c);
    b.can_fly = true;
    b.flying = true;
    b.can_fly = false;
    for _ in 0..240 {
        b.step(&w, &c, 0.0, &MoveInput::default(), 1.0 / 120.0);
    }
    assert!(!b.flying && b.pos.y < 9.0);
}

#[test]
fn ctrl_tap_keeps_sprinting_until_forward_released() {
    let w = GridView::flat();
    let mut p = creative(&w);
    let walk = |sprint_pressed| FrameInput {
        sprint_pressed,
        movement: MoveInput {
            forward: 1.0,
            ..Default::default()
        },
        ..Default::default()
    };
    p.update(&w, &walk(true), FRAME);
    for _ in 0..90 {
        p.update(&w, &walk(false), FRAME);
    }
    assert!(p.body.sprinting);
    for _ in 0..10 {
        p.update(&w, &FrameInput::default(), FRAME);
    }
    assert!(!p.body.sprinting);
}

#[test]
fn double_tap_forward_sprints() {
    let w = GridView::flat();
    let mut p = creative(&w);
    let fwd = |on: bool| FrameInput {
        movement: MoveInput {
            forward: f32::from(on),
            ..Default::default()
        },
        ..Default::default()
    };
    for on in [true, false, false, true] {
        p.update(&w, &fwd(on), FRAME);
    }
    for _ in 0..30 {
        p.update(&w, &fwd(true), FRAME);
    }
    assert!(p.body.sprinting);
}

#[test]
fn walking_into_a_wall_ends_the_sprint_lock() {
    let mut w = GridView::flat();
    for y in 0..3 {
        w.block(0, y, -3);
    }
    let mut p = creative(&w);
    let walk = |pressed| FrameInput {
        sprint_pressed: pressed,
        movement: MoveInput {
            forward: 1.0,
            ..Default::default()
        },
        ..Default::default()
    };
    p.update(&w, &walk(true), FRAME);
    for _ in 0..180 {
        p.update(&w, &walk(false), FRAME);
    }
    assert!(!p.body.sprinting);
}

/// 松开按键后水平方向走了多远（方块）、用了多久（秒）。
fn stop_after(c: &PlayerConfig, b: &mut Body, w: &GridView) -> (f32, f32) {
    let (start, dt) = (b.pos, 1.0 / 120.0);
    let mut t = 0.0;
    while Vec2::new(b.vel.x, b.vel.z).length() > 0.05 && t < 3.0 {
        b.step(w, c, 0.0, &MoveInput::default(), dt);
        t += dt;
    }
    (Vec2::new(b.pos.x - start.x, b.pos.z - start.z).length(), t)
}

#[test]
fn ground_stops_almost_instantly_and_starts_quickly() {
    let (w, c) = (GridView::flat(), PlayerConfig::default());
    let mut b = Body::new(Vec3::new(0.5, 0.0, 0.5), &c);
    let go = MoveInput {
        forward: 1.0,
        sprint: true,
        ..Default::default()
    };
    let mut t = 0.0;
    while b.vel.length() < c.sprint_speed * 0.95 {
        b.step(&w, &c, 0.0, &go, 1.0 / 120.0);
        t += 1.0 / 120.0;
    }
    assert!(t < 0.1, "起步到 95% 速度用了 {t} 秒");
    let (dist, secs) = stop_after(&c, &mut b, &w);
    assert!(
        dist < 0.2 && secs < 0.1,
        "疾跑松键后滑了 {dist} 格、{secs} 秒"
    );
}

#[test]
fn flying_stops_within_a_quarter_second() {
    let (w, c) = (GridView::flat(), PlayerConfig::default());
    for sprint in [false, true] {
        let mut b = Body::new(Vec3::new(0.5, 20.0, 0.5), &c);
        b.can_fly = true;
        b.flying = true;
        let go = MoveInput {
            forward: 1.0,
            sprint,
            ..Default::default()
        };
        for _ in 0..240 {
            b.step(&w, &c, 0.0, &go, 1.0 / 120.0);
        }
        let (dist, secs) = stop_after(&c, &mut b, &w);
        assert!(secs < 0.25, "飞行（疾跑 {sprint}）松键后 {secs} 秒才停");
        assert!(dist < 1.5, "飞行（疾跑 {sprint}）松键后滑了 {dist} 格");
    }
}

#[test]
fn air_slows_down_quickly_after_release() {
    let (w, c) = (GridView::flat(), PlayerConfig::default());
    let mut b = Body::new(Vec3::new(0.5, 30.0, 0.5), &c);
    let go = MoveInput {
        forward: 1.0,
        sprint: true,
        ..Default::default()
    };
    for _ in 0..60 {
        b.step(&w, &c, 0.0, &go, 1.0 / 120.0);
    }
    assert!(!b.on_ground);
    let (_, secs) = stop_after(&c, &mut b, &w);
    assert!(secs < 0.7, "空中松键后 {secs} 秒才停");
}
