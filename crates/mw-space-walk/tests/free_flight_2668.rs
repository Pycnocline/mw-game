//! #2668 大环无远程引力、外壁切向释放与空中停转/反转惯性验收测试。
use glam::Vec3;
use mw_motion::{Drive, Pose, Quat, Seat, Time};
use mw_physics::FIXED_DT;
use mw_player::testing::GridView;
use mw_player::{MoveInput, Player, PlayerConfig};
use mw_ring::RingShape;
use mw_space::{Grid, Hold, Mover, Placed};
use mw_space_store::{SpaceKey, Spaces, Wrap};
use mw_space_walk::{Nearby, Rider, Ring};
use mw_world::{BlockDef, BlockId, BlockPos, Registry};
use std::f64::consts::TAU;

fn make_ring() -> (Registry, Spaces, SpaceKey) {
    let mut reg = Registry::new();
    reg.register(BlockDef::solid("base:stone", 0)).unwrap();
    let mut spaces = Spaces::new();
    let key = spaces.create(Wrap::new(480, 80));
    let space = spaces.get_mut(key).unwrap();
    for u in 0..480 {
        for s in 0..80 {
            for h in -3..0 {
                space.set(BlockPos::new(u, h, s), BlockId(1)).unwrap();
            }
        }
    }
    (reg, spaces, key)
}

#[test]
fn non_contact_free_float_stays_outside_ring_under_touch_and_never_holds() {
    let (reg, spaces, key) = make_ring();
    let land = GridView::flat();
    let placed = Placed {
        grid: Grid::Ring(RingShape::legacy()),
        pose: Pose {
            at: [0.0, 200.0, 0.0],
            turn: Quat::IDENTITY,
            velocity: [0.0; 3],
            spin: [0.0, 0.0, TAU / 30.0],
        },
    };
    for hold in [Hold::Touch { leave: 16.0 }, Hold::Never] {
        // 外壁外侧 8 格与环孔内部均无接触，不得进入大环坐标系。
        for pos in [Vec3::new(0.0, 200.0, 0.0), Vec3::new(90.4, 200.0, 0.0)] {
            let mut player = Player::new(pos, PlayerConfig::default());
            player.body.flying = matches!(hold, Hold::Never);
            let mut rider = Rider::default();
            let near = Nearby {
                key,
                space: spaces.get(key).unwrap(),
                placed,
                hold,
                priority: 0,
            };
            let out = rider.update(&mut player, &[near], &land, &reg, 1.0 / 60.0);
            assert!(!out.switched && rider.current().is_none());
            assert!(!player.body.on_ground);
        }
    }
}

#[test]
fn outer_hull_release_flies_tangentially_and_mirrors_on_reverse_spin() {
    let shape = RingShape::legacy();
    let r_out = shape.radius() + shape.rim(); // 480/(2π) + 6 ≈ 82.394
    assert!((r_out - 82.394_373).abs() < 1e-3);
    for sign in [1.0, -1.0] {
        let omega = sign * TAU / 30.0;
        let placed = Placed {
            grid: Grid::Ring(shape),
            pose: Pose {
                at: [0.0; 3],
                turn: Quat::IDENTITY,
                velocity: [0.0; 3],
                spin: [0.0, 0.0, omega],
            },
        };
        let outer = placed.leave(Mover {
            at: [120.0, 0.0, 50.0], // u = 120 处位于 +X 外壁
            velocity: [0.0; 3],
        });
        let v_tan = outer.velocity[0].hypot(outer.velocity[1]);
        assert!((v_tan - 17.2566).abs() < 1e-2, "v_tan={v_tan}");
        let p_after = [
            outer.at[0] + outer.velocity[0],
            outer.at[1] + outer.velocity[1],
            outer.at[2] + outer.velocity[2],
        ];
        let dr = p_after[0].hypot(p_after[1]) - r_out;
        assert!((dr - 1.788).abs() < 0.02, "dr={dr}");
    }
}

#[test]
fn airborne_player_keeps_exact_inertial_velocity_when_ring_stops_or_reverses() {
    let (reg, spaces, key) = make_ring();
    let shape = RingShape::legacy();
    let omega = TAU / 30.0;
    let ring_spin = Ring {
        seat: Seat {
            at: [0.0, 200.0, 0.0],
            turn: Quat::IDENTITY,
        },
        drive: Drive::steady(0, 0.0, 1.0 / 30.0),
    };
    let (placed0, sample0) = ring_spin
        .frame_sample_for(shape, Time::from_ms(0), [0.0; 3])
        .unwrap();
    let mut player = Player::new(Vec3::new(10.5, 0.0, 10.5), PlayerConfig::default());
    let mut rider = Rider::inside(key, placed0);
    let near0 = Nearby {
        key,
        space: spaces.get(key).unwrap(),
        placed: placed0,
        hold: Hold::Touch { leave: 16.0 },
        priority: 0,
    };

    // 先在旋转内甲板上稳站，再起跳脱离甲板。
    for _ in 0..10 {
        rider.step_ring_physics(
            &mut player,
            &near0,
            &sample0,
            &MoveInput::default(),
            &reg,
            FIXED_DT as f32,
        );
    }
    assert!(player.body.on_ground);
    let jump = MoveInput {
        jump: true,
        ..MoveInput::default()
    };
    let c_jump =
        rider.step_ring_physics(&mut player, &near0, &sample0, &jump, &reg, FIXED_DT as f32);
    assert!(!c_jump.is_supported() && !player.body.on_ground);

    // 记录起跳瞬间的惯性系位置和速度。
    let start_outer = placed0.leave(Mover {
        at: player.body.pos.as_dvec3().to_array(),
        velocity: player.body.vel.as_dvec3().to_array(),
    });
    assert!(start_outer.velocity[0].hypot(start_outer.velocity[1]) > 10.0);

    // 起跳后立刻将大环刹停或反转，空中玩家的外层速度与轨迹绝不得被拖曳。
    for target_rev_s in [0.0, -1.0 / 30.0] {
        let mut p = Player::new(player.body.pos, PlayerConfig::default());
        p.body = player.body.clone();
        p.look = player.look;
        p.carry(mw_player::Carried {
            pos: player.body.pos,
            previous: player.previous(),
            vel: player.body.vel,
            look: player.look,
        });
        let mut r = rider.clone();
        let ring_next = Ring {
            drive: Drive::steady(0, 0.0, target_rev_s),
            ..ring_spin
        };
        let steps = 30usize;
        for step in 1..=steps {
            let now = Time::from_ms((step as f64 * FIXED_DT * 1000.0).round() as i64);
            let (placed_k, sample_k) = ring_next.frame_sample_for(shape, now, [0.0; 3]).unwrap();
            let near_k = Nearby {
                key,
                space: spaces.get(key).unwrap(),
                placed: placed_k,
                hold: Hold::Touch { leave: 16.0 },
                priority: 0,
            };
            r.step_ring_physics(
                &mut p,
                &near_k,
                &sample_k,
                &MoveInput::default(),
                &reg,
                FIXED_DT as f32,
            );
            let got = placed_k.leave(Mover {
                at: p.body.pos.as_dvec3().to_array(),
                velocity: p.body.vel.as_dvec3().to_array(),
            });
            let t = step as f64 * FIXED_DT;
            for axis in 0..3 {
                let want_p = start_outer.at[axis] + start_outer.velocity[axis] * t;
                assert!(
                    (got.at[axis] - want_p).abs() < 0.02,
                    "rev={target_rev_s}, step={step}, axis={axis}: got={got:?}, want_p={want_p}"
                );
                assert!(
                    (got.velocity[axis] - start_outer.velocity[axis]).abs() < 1e-3,
                    "rev={target_rev_s}, step={step}, axis={axis}: got={got:?}, start={start_outer:?}"
                );
            }
        }
    }
    let _ = omega;
}
