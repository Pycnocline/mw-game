//! #2483 标准大环验收测试：周期变速、一圈漂移、停转惯性、入舱三态、接缝、挖空、删站与速度可逆性。
use glam::Vec3;
use mw_motion::{Pose, Quat, Seat, Time};
use mw_physics::{
    enter_frame, leave_frame, ContactState, FrameSample, MaterialDef, MaterialId, FIXED_DT,
};
use mw_player::testing::GridView;
use mw_player::{MoveInput, Player, PlayerConfig};
use mw_ring::{RingShape, Zone};
use mw_space::{Grid, Hold, Mover, Placed};
use mw_space_store::{SpaceKey, Spaces, Wrap};
use mw_space_walk::{
    ring_force_source, step_ring_point, ForceSource, Nearby, Rider, Ring, SurfaceContactInput,
};
use mw_world::{BlockDef, BlockId, BlockPos, Registry, AIR};
use std::f64::consts::TAU;

fn stone_mat() -> (MaterialId, MaterialId, MaterialDef) {
    (
        MaterialId("base:player".into()),
        MaterialId("base:stone".into()),
        MaterialDef {
            static_friction: 0.9,
            kinetic_friction: 0.75,
            restitution: 0.0,
        },
    )
}

fn mat_with(mu_s: f32, mu_k: f32) -> (MaterialId, MaterialId, MaterialDef) {
    (
        MaterialId("base:player".into()),
        MaterialId("test:deck".into()),
        MaterialDef {
            static_friction: mu_s,
            kinetic_friction: mu_k,
            restitution: 0.0,
        },
    )
}

fn ring_placed(omega_z: f64, angle: f64) -> Placed {
    Placed {
        grid: Grid::Ring(RingShape::legacy()),
        pose: Pose {
            at: [0.0, 200.0, 0.0],
            turn: Quat::about([0.0, 0.0, 1.0], angle),
            velocity: [0.0; 3],
            spin: [0.0, 0.0, omega_z],
        },
    }
}

fn ring_sample(omega_z: f64, alpha_z: f64) -> FrameSample {
    FrameSample {
        time_ms: 0,
        origin: [0.0, 200.0, 0.0],
        gravity_local: [0.0; 3],
        origin_accel_local: [0.0; 3],
        spin_local: [0.0, 0.0, omega_z],
        spin_accel_local: [0.0, 0.0, alpha_z],
    }
}

fn input_for(
    feet_touching: bool,
    zone: Zone,
    mat: (MaterialId, MaterialId, MaterialDef),
) -> SurfaceContactInput {
    SurfaceContactInput {
        mass: 1.0,
        feet_touching,
        gap: 0.0,
        zone,
        material_a: mat.0,
        material_b: mat.1,
        effective: mat.2,
        constraint: None,
        wish_vel_local: None,
    }
}

fn make_ring_world() -> (Registry, Spaces, SpaceKey) {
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
fn standard_ring_period_ramp_full_rev_drift_and_stop_inertia() {
    let r_in = RingShape::legacy().inner_deck_radius();
    assert!((r_in - 70.394_373).abs() < 1e-3, "r_in={r_in}");
    let ring = Ring {
        seat: Seat {
            at: [0.0, 200.0, 0.0],
            turn: Quat::IDENTITY,
        },
        drive: Ring::drive_between_periods(0, 30.0, 15.0, 4000),
    };
    let (placed_30, sample_30) = ring
        .frame_sample_for(RingShape::legacy(), Time::from_ms(0), [0.0; 3])
        .unwrap();
    let (placed_15, sample_15) = ring
        .frame_sample_for(RingShape::legacy(), Time::from_ms(4000), [0.0; 3])
        .unwrap();
    let input = input_for(true, Zone::Inner, stone_mat());

    let mut m30 = Mover {
        at: [10.0, 0.0, 10.5],
        velocity: [0.0; 3],
    };
    let (c30, _) = step_ring_point(&placed_30, &sample_30, &mut m30, &input, FIXED_DT);
    assert!((c30.normal_load_per_mass - 3.088).abs() / 3.088 < 0.02);

    let mut m15 = Mover {
        at: [10.0, 0.0, 10.5],
        velocity: [0.0; 3],
    };
    let (c15, _) = step_ring_point(&placed_15, &sample_15, &mut m15, &input, FIXED_DT);
    assert!((c15.normal_load_per_mass - 12.351).abs() / 12.351 < 0.02);

    // 无输入连续转一圈，相对地标漂移 < 0.05。
    let omega = TAU / 30.0;
    let start_u = 10.0;
    let mut mover = Mover {
        at: [start_u, 0.0, 10.5],
        velocity: [0.0; 3],
    };
    for k in 0..(30.0 / FIXED_DT).round() as usize {
        let p = ring_placed(omega, omega * k as f64 * FIXED_DT);
        let s = ring_sample(omega, 0.0);
        let (c, _) = step_ring_point(&p, &s, &mut mover, &input, FIXED_DT);
        assert!(c.is_supported() && c.state == ContactState::Static);
    }
    assert!((mover.at[0] - start_u).abs() < 0.05);

    // 停转后相对静止试件载荷为零；光滑内壁上滑行者保留切向惯性（真实曲率压力为 v²/r）。
    let p0 = ring_placed(0.0, 0.0);
    let s0 = ring_sample(0.0, 0.0);
    let mut still = Mover {
        at: [10.0, 0.0, 10.5],
        velocity: [0.0; 3],
    };
    let (c0, _) = step_ring_point(&p0, &s0, &mut still, &input, FIXED_DT);
    assert_eq!(c0.normal_load_per_mass, 0.0);
    assert!(!c0.is_supported() && c0.state == ContactState::None);

    let slick = input_for(true, Zone::Inner, mat_with(0.0, 0.0));
    let mut slider = Mover {
        at: [10.0, 0.0, 10.5],
        velocity: [4.0, 0.0, 0.0],
    };
    for _ in 0..60 {
        let (c, _) = step_ring_point(&p0, &s0, &mut slider, &slick, FIXED_DT);
        assert!((c.normal_load_per_mass - 16.0 / r_in).abs() < 0.02);
    }
    assert!((slider.velocity[0] - 4.0).abs() < 0.05);

    let mut floater = Mover {
        at: [10.0, 0.5, 10.5],
        velocity: [4.0, 0.0, 0.0],
    };
    let air = input_for(false, Zone::Inner, stone_mat());
    for _ in 0..60 {
        let (c, _) = step_ring_point(&p0, &s0, &mut floater, &air, FIXED_DT);
        assert_eq!(c.normal_load_per_mass, 0.0);
    }
    assert!((floater.velocity[0] - 4.0).abs() < 0.05);
}

#[test]
fn volume_entry_seam_dig_removed_station_and_velocity_reversibility() {
    let (reg, mut spaces, key) = make_ring_world();
    let omega = TAU / 30.0;
    let placed = ring_placed(omega, 0.0);
    let sample = ring_sample(omega, 0.0);
    let hold = Hold::Field {
        enter: 12.0,
        leave: 16.0,
    };
    let land = GridView::flat();

    // 进入舱内但未触地：in_volume=true, feet_touching=false, normal_load=0, on_ground=false。
    let near_deck = Vec3::from(placed.point_out([10.0, 5.0, 10.5]).map(|v| v as f32));
    let mut player = Player::new(near_deck, PlayerConfig::default());
    let mut rider = Rider::default();
    let near = Nearby {
        key,
        space: spaces.get(key).unwrap(),
        placed,
        hold,
        priority: 0,
    };
    let out = rider.update(&mut player, &[near], &land, &reg, 1.0 / 60.0);
    assert!(out.switched && rider.current() == Some(key));
    assert!(rider.contact().in_volume && !rider.contact().feet_touching);
    assert_eq!(rider.contact().normal_load_per_mass, 0.0);
    assert!(!player.body.on_ground);

    // 同一时刻地面 -> 空间 -> 地面速度严格可逆。
    let outer = Mover {
        at: [10.0, 270.0, 0.0],
        velocity: [3.0, -1.5, 2.0],
    };
    let back = leave_frame(&placed, enter_frame(&placed, outer));
    for i in 0..3 {
        assert!((back.velocity[i] - outer.velocity[i]).abs() < 1e-6);
    }

    // 跨首尾接缝与脚下挖空。
    let mut rider_on = Rider::inside(key, placed);
    let mut p_seam = Player::new(Vec3::new(479.9, 0.0, 10.5), PlayerConfig::default());
    p_seam.body.vel = Vec3::new(2.0, 0.0, 0.0);
    let near = Nearby {
        key,
        space: spaces.get(key).unwrap(),
        placed,
        hold,
        priority: 0,
    };
    for _ in 0..20 {
        rider_on.step_ring_physics(
            &mut p_seam,
            &near,
            &sample,
            &MoveInput::default(),
            &reg,
            1.0 / 60.0,
        );
    }
    assert!((0.0..480.0).contains(&p_seam.body.pos.x));
    assert!(p_seam.body.on_ground);

    // 挖空脚下：立即失重无支撑。
    let (bx, bz) = (
        p_seam.body.pos.x.floor() as i32,
        p_seam.body.pos.z.floor() as i32,
    );
    for dx in -1..=1 {
        for dz in -1..=1 {
            spaces
                .get_mut(key)
                .unwrap()
                .set(BlockPos::new(bx + dx, -1, bz + dz), AIR);
        }
    }
    let near = Nearby {
        key,
        space: spaces.get(key).unwrap(),
        placed,
        hold,
        priority: 0,
    };
    let c_hole = rider_on.step_ring_physics(
        &mut p_seam,
        &near,
        &sample,
        &MoveInput::default(),
        &reg,
        1.0 / 60.0,
    );
    assert!(!c_hole.feet_touching && c_hole.normal_load_per_mass == 0.0 && !p_seam.body.on_ground);

    // 站体移除：安全退回外层且保持视点处世界速度。
    let eye_pos = p_seam.body.pos.as_vec3() + Vec3::Y * p_seam.body.eye_height;
    let vel_before = leave_frame(
        &placed,
        Mover {
            at: eye_pos.as_dvec3().to_array(),
            velocity: p_seam.body.vel.as_dvec3().to_array(),
        },
    );
    let out_gone = rider_on.update(&mut p_seam, &[], &land, &reg, 1.0 / 60.0);
    assert!(out_gone.switched && rider_on.current().is_none());
    for i in 0..3 {
        assert!((f64::from(p_seam.body.vel[i]) - vel_before.velocity[i]).abs() < 1e-4);
    }

    // #2079 三类分区受力来源核对。
    let cases = [
        (Zone::Inner, 3.0, false, ForceSource::CentrifugalAndContact),
        (Zone::Outer, 3.0, false, ForceSource::Unsupported),
        (Zone::Outer, 3.0, true, ForceSource::ExplicitConstraint),
        (Zone::Rim, 2.0, false, ForceSource::CentrifugalAndContact),
    ];
    for (zone, load, held, want) in cases {
        assert_eq!(ring_force_source(zone, load, held), want);
    }
}
