//! 上下会动的空间：真实位置、速度和视线都不能跳。
use mw_motion::{Pose, Quat};
use mw_ring::RingShape;
use mw_space::{Grid, Look, Mover, Placed, View};

fn spaces() -> Vec<Placed> {
    let tilt = Quat::about([0.6, 0.0, 0.8], 0.9);
    let pose = Pose {
        at: [120.0, 111.0, -50.0],
        turn: tilt,
        velocity: [3.0, -1.0, 0.5],
        spin: [0.0, 0.02, 0.05],
    };
    [Grid::Straight, Grid::Ring(RingShape::standard())]
        .into_iter()
        .flat_map(|grid| [Pose::REST, pose].map(|pose| Placed { grid, pose }))
        .collect()
}

fn points() -> impl Iterator<Item = [f64; 3]> {
    (0..40).flat_map(|i| {
        (0..20).map(move |j| {
            [
                f64::from(i) * 12.0 + 0.4,
                0.5 + f64::from(j % 4),
                f64::from(j) * 4.0 + 0.3,
            ]
        })
    })
}

fn gap(a: [f64; 3], b: [f64; 3]) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1]).hypot(a[2] - b[2])
}

#[test]
fn leaving_and_entering_changes_nothing() {
    for space in spaces() {
        for at in points() {
            let inside = Mover {
                at,
                velocity: [4.3, -2.0, 1.1],
            };
            let back = space.enter(space.leave(inside));
            assert!(gap(back.at, at) < 1e-8, "{at:?} 回到 {:?}", back.at);
            assert!(gap(back.velocity, inside.velocity) < 1e-9);
        }
    }
}

/// 速度换算对照位移：空间走一小段时间，人在格子里也走一小段，外层位移要等于外层速度乘时间。
#[test]
fn outer_velocity_matches_the_actual_displacement() {
    let dt = 1e-6;
    for space in spaces() {
        let p = space.pose;
        let speed = gap(p.spin, [0.0; 3]);
        let step = if speed > 0.0 {
            Quat::about(p.spin.map(|v| v / speed), speed * dt)
        } else {
            Quat::IDENTITY
        };
        let later = Placed {
            grid: space.grid,
            pose: Pose {
                at: [0, 1, 2].map(|i| p.at[i] + p.velocity[i] * dt),
                turn: step.then_inner(p.turn),
                ..p
            },
        };
        for at in points() {
            let m = Mover {
                at,
                velocity: [4.3, -2.0, 1.1],
            };
            let own = m.velocity;
            let pace = space.grid.pace(at, own);
            let moved = later.point_out([0, 1, 2].map(|i| at[i] + pace[i] * dt));
            let out = space.leave(m);
            let real = [0, 1, 2].map(|i| (moved[i] - out.at[i]) / dt);
            assert!(
                gap(real, out.velocity) < 1e-3,
                "{at:?}: {real:?} 与 {:?}",
                out.velocity
            );
        }
    }
}

#[test]
fn standing_still_rides_along() {
    for space in spaces() {
        let at = [30.0, 0.0, 5.0];
        let out = space.leave(Mover {
            at,
            velocity: [0.0; 3],
        });
        assert!(gap(out.velocity, space.pose.surface_velocity(out.at)) < 1e-12);
    }
}

fn angle(a: Quat, b: Quat) -> f64 {
    let w = a.inverse().then_inner(b).0[3].abs().min(1.0);
    2.0 * w.acos()
}

/// 换空间的那一帧画面完全不变，随后平稳扶正，视线不偏。
#[test]
fn the_camera_does_not_jump_and_then_levels_out() {
    for space in spaces() {
        for at in points() {
            for look in [(0.3, 0.2), (2.9, -1.2), (-1.0, 1.5)] {
                let camera = Look {
                    yaw: look.0,
                    pitch: look.1,
                }
                .turn();
                let ground = space.turn_at(at);
                let mut view = View::reframe(camera, ground, 1.55);
                assert!(angle(view.camera(ground), camera) < 1e-6);
                assert!(view.look.pitch.abs() <= 1.55);
                let (mut last, dt) = (view.camera(ground), 1.0 / 60.0);
                for _ in 0..180 {
                    view.settle.advance(dt);
                    let now = view.camera(ground);
                    assert!(angle(last, now) / dt < 2.2, "扶正太快");
                    last = now;
                }
                assert!(view.settle.done());
                assert!(angle(last, ground.then_inner(view.look.turn())) < 1e-6);
            }
        }
    }
}

/// 从正头顶翻过来时视线没有水平方向，也要得到有效的偏航。
#[test]
fn looking_straight_up_keeps_a_heading() {
    let up = Look {
        yaw: 0.8,
        pitch: std::f64::consts::FRAC_PI_2,
    };
    let view = View::reframe(up.turn(), Quat::IDENTITY, 1.55);
    assert!((view.look.yaw - 0.8).abs() < 1e-6, "{:?}", view.look);
    assert!((view.look.pitch - 1.55).abs() < 1e-9);
}
