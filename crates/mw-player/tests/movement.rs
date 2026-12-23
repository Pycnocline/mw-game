use glam::Vec3;
use mw_player::testing::GridView;
use mw_player::CellVec;
use mw_player::{Body, FrameInput, MoveInput, Player, PlayerConfig};

const DT: f32 = 1.0 / 120.0;

fn run(b: &mut Body, w: &GridView, c: &PlayerConfig, i: MoveInput, secs: f32) {
    for _ in 0..(secs / DT).round() as u32 {
        b.step(w, c, 0.0, &i, DT);
    }
}

fn fwd() -> MoveInput {
    MoveInput {
        forward: 1.0,
        ..Default::default()
    }
}

#[test]
fn falls_and_lands_on_floor() {
    let (w, c) = (GridView::flat(), PlayerConfig::default());
    let mut b = Body::new(Vec3::new(0.5, 5.0, 0.5), &c);
    let mut landing = None;
    for _ in 0..240 {
        landing = landing.or(b.step(&w, &c, 0.0, &MoveInput::default(), DT).landed);
    }
    assert!(b.on_ground && b.pos.y.abs() < 1e-3, "{:?}", b.pos);
    let l = landing.expect("landing event");
    assert!((l.fall - 5.0).abs() < 0.1);
}

#[test]
fn walk_and_sprint_reach_configured_speed() {
    let (w, c) = (GridView::flat(), PlayerConfig::default());
    let mut b = Body::new(Vec3::new(0.5, 0.0, 0.5), &c);
    run(&mut b, &w, &c, fwd(), 1.0);
    assert!((b.vel.z.abs() - c.walk_speed).abs() < 0.01);
    run(
        &mut b,
        &w,
        &c,
        MoveInput {
            sprint: true,
            ..fwd()
        },
        1.0,
    );
    assert!((b.vel.z.abs() - c.sprint_speed).abs() < 0.01);
    run(&mut b, &w, &c, MoveInput::default(), 0.5);
    assert!(b.vel.length() < 1e-3, "friction stops the body");
}

#[test]
fn jump_height_matches_physics() {
    let (w, c) = (GridView::flat(), PlayerConfig::default());
    let mut b = Body::new(Vec3::new(0.5, 0.0, 0.5), &c);
    run(&mut b, &w, &c, MoveInput::default(), 0.1);
    let mut top = 0.0f32;
    let up = MoveInput {
        jump: true,
        ..Default::default()
    };
    b.step(&w, &c, 0.0, &up, DT);
    for _ in 0..120 {
        b.step(&w, &c, 0.0, &MoveInput::default(), DT);
        top = top.max(b.pos.y as f32);
    }
    let expect = c.jump_speed * c.jump_speed / (2.0 * c.gravity);
    assert!((top - expect).abs() < 0.05, "{top} vs {expect}");
}

#[test]
fn jump_buffer_and_coyote_time() {
    let (mut w, c) = (GridView::flat(), PlayerConfig::default());
    w.block(0, 0, 0);
    let mut b = Body::new(Vec3::new(0.5, 1.0, 0.5), &c);
    run(&mut b, &w, &c, MoveInput::default(), 0.1);
    // 在落地前 0.05 秒按下跳跃，落地后立即起跳
    let mut b2 = Body::new(Vec3::new(5.5, 0.1, 5.5), &c);
    let up = MoveInput {
        jump: true,
        ..Default::default()
    };
    let r = b2.step(&w, &c, 0.0, &up, DT);
    assert!(!r.jumped);
    let mut jumped = false;
    for _ in 0..30 {
        jumped |= b2.step(&w, &c, 0.0, &MoveInput::default(), DT).jumped;
    }
    assert!(jumped, "buffered jump fires on landing");
    // 走下平台后的土狼时间内仍可跳
    let mut b3 = Body::new(Vec3::new(0.5, 1.0, 0.5), &c);
    run(&mut b3, &w, &c, MoveInput::default(), 0.1);
    b3.pos.x = 1.4;
    b3.step(&w, &c, 0.0, &MoveInput::default(), DT);
    assert!(!b3.on_ground);
    let r = b3.step(&w, &c, 0.0, &up, DT);
    assert!(r.jumped);
}

#[test]
fn wall_blocks_and_slides() {
    let (mut w, c) = (GridView::flat(), PlayerConfig::default());
    for x in -3..12 {
        for y in 0..3 {
            w.block(x, y, -2);
        }
    }
    let mut b = Body::new(Vec3::new(0.5, 0.0, 0.5), &c);
    run(
        &mut b,
        &w,
        &c,
        MoveInput {
            forward: 1.0,
            right: 1.0,
            ..Default::default()
        },
        1.5,
    );
    assert!(
        b.pos.z as f32 - c.radius >= -1.0 - 1e-3,
        "stopped by wall: {:?}",
        b.pos
    );
    assert!(b.pos.x > 1.5, "slid along the wall: {:?}", b.pos);
}

#[test]
fn steps_up_low_slab_but_not_full_block() {
    let (mut w, c) = (GridView::flat(), PlayerConfig::default());
    w.slab(0, 0, -2, 0.5);
    w.block(3, 0, -2);
    let mut b = Body::new(Vec3::new(0.5, 0.0, 0.5), &c);
    let mut stepped = false;
    for _ in 0..240 {
        stepped |= b.step(&w, &c, 0.0, &fwd(), DT).stepped_up;
    }
    assert!(stepped && b.pos.z < -2.0 && (b.pos.y - 0.0).abs() < 0.6);
    let mut b = Body::new(Vec3::new(3.5, 0.0, 0.5), &c);
    run(&mut b, &w, &c, fwd(), 2.0);
    assert!(
        b.pos.z > -1.0 && b.pos.y < 0.01,
        "full block needs a jump: {:?}",
        b.pos
    );
}

#[test]
fn sneak_stops_at_edge() {
    let (mut w, c) = (GridView::flat(), PlayerConfig::default());
    w.floor_y = -50;
    for x in -1..=1 {
        for z in -3..=3 {
            w.block(x, 0, z);
        }
    }
    let go = MoveInput {
        forward: 1.0,
        sneak: true,
        ..Default::default()
    };
    let mut b = Body::new(Vec3::new(0.5, 1.0, 0.5), &c);
    run(&mut b, &w, &c, go, 5.0);
    assert!(
        b.on_ground && b.pos.y > 0.99,
        "sneaking stays on the platform: {:?}",
        b.pos
    );
    assert!(
        b.pos.z > -3.5 - 1e-3 && b.pos.z < -3.0,
        "reached the rim: {:?}",
        b.pos
    );
    let mut b = Body::new(Vec3::new(0.5, 1.0, 0.5), &c);
    run(
        &mut b,
        &w,
        &c,
        MoveInput {
            forward: 1.0,
            ..Default::default()
        },
        3.0,
    );
    assert!(b.pos.y < 0.0, "walking falls off: {:?}", b.pos);
}

#[test]
fn swim_up_and_climb_out() {
    let (mut w, c) = (GridView::flat(), PlayerConfig::default());
    w.water_box(CellVec::new(-3, 0, -3), CellVec::new(3, 2, 3));
    for y in 0..4 {
        w.block(0, y, -5);
        w.block(-1, y, -5);
        w.block(1, y, -5);
    }
    // 岸：z<=-4 处有高 3 的平台
    for x in -3..=3 {
        for z in -8..=-4 {
            for y in 0..3 {
                w.block(x, y, z);
            }
        }
    }
    let mut b = Body::new(Vec3::new(0.5, 0.2, 0.5), &c);
    run(&mut b, &w, &c, MoveInput::default(), 0.5);
    assert!(b.in_liquid);
    let up = MoveInput {
        jump: true,
        ..Default::default()
    };
    run(&mut b, &w, &c, up, 1.0);
    assert!(b.pos.y > 1.0, "rose: {:?}", b.pos);
    assert!(b.vel.length() < 6.0);
}

#[test]
fn trajectory_is_independent_of_frame_rate() {
    let w = GridView::flat();
    let end = |fps: f32| {
        let mut p = Player::new(Vec3::new(0.5, 0.0, 0.5), PlayerConfig::default());
        let input = FrameInput {
            movement: fwd(),
            ..Default::default()
        };
        let n = (fps * 2.0) as u32;
        for _ in 0..n {
            p.update(&w, &input, 1.0 / fps);
        }
        p.body.pos
    };
    let (a, b, c) = (end(30.0), end(60.0), end(144.0));
    assert!(
        (a - b).length() < 0.05 && (b - c).length() < 0.05,
        "{a:?} {b:?} {c:?}"
    );
}

#[test]
fn gliding_caps_the_fall_and_lands_softly() {
    let w = GridView::flat();
    let c = PlayerConfig {
        glide: Some((2.0, 8.0)),
        ..PlayerConfig::default()
    };
    let mut b = Body::new(Vec3::new(0.5, 10.0, 0.5), &c);
    run(&mut b, &w, &c, MoveInput::default(), 1.0);
    // 朝向 0 是 -z。
    assert!((b.vel.y + 2.0).abs() < 1e-3, "下落限到 2：{}", b.vel.y);
    assert!((b.vel.z + 8.0).abs() < 1e-3, "水平 8：{}", b.vel.z);
    let mut landing = None;
    for _ in 0..600 {
        landing = landing.or(b.step(&w, &c, 0.0, &MoveInput::default(), DT).landed);
    }
    let l = landing.expect("落地");
    assert!(l.fall < 0.1, "滑翔落地不算坠落：{}", l.fall);
}
