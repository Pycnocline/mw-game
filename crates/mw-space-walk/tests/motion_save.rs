//! #2487 大环运动状态存档往返、变速中段四工况对照、旧档迁移与损坏拒读测试。
use glam::Vec3;
use mw_motion::{Drive, Quat, Seat, Time};
use mw_physics::{MaterialDef, MaterialId, FIXED_DT};
use mw_player::{Carried, Look};
use mw_ring::{RingShape, Zone};
use mw_space::Mover;
use mw_space_walk::{
    decode_ring_state, encode_ring_state, step_ring_point, Ring, RingSaveState, SavedRingPlayer,
    SurfaceContactInput, RING_NOTE_VERSION,
};

fn stone_input(feet_touching: bool) -> SurfaceContactInput {
    SurfaceContactInput {
        mass: 1.0,
        feet_touching,
        gap: if feet_touching { 0.0 } else { 1.0 },
        zone: Zone::Inner,
        material_a: MaterialId("base:player".into()),
        material_b: MaterialId("base:stone".into()),
        effective: MaterialDef {
            static_friction: 0.9,
            kinetic_friction: 0.75,
            restitution: 0.0,
        },
        constraint: None,
        wish_vel_local: None,
    }
}

fn ice_input(feet_touching: bool) -> SurfaceContactInput {
    SurfaceContactInput {
        mass: 1.0,
        feet_touching,
        gap: if feet_touching { 0.0 } else { 1.0 },
        zone: Zone::Inner,
        material_a: MaterialId("base:player".into()),
        material_b: MaterialId("base:ice".into()),
        effective: MaterialDef {
            static_friction: 0.05,
            kinetic_friction: 0.02,
            restitution: 0.0,
        },
        constraint: None,
        wish_vel_local: None,
    }
}

fn ramping_ring() -> Ring {
    Ring {
        seat: Seat {
            at: [0.5, 200.0, -10.0],
            turn: Quat::about([0.0, 1.0, 0.0], 0.3),
        },
        drive: Ring::drive_between_periods(0, 20.0, 8.0, 4000),
    }
}

fn assert_state_roundtrip(
    label: &str,
    ring: Ring,
    start_ms: u64,
    init: Mover,
    feet_touching: bool,
    input: &SurfaceContactInput,
    check_recontact: bool,
) {
    let steps_before = 120usize;
    let steps_after = 120usize; // 1.0 s at 120 Hz
    let step_ms = |k: usize| start_ms + (k as u64 * 1000) / 120;

    let shape = RingShape::standard();
    let mut cont = init;
    let mut cont_contact = None;
    let mut cont_recontact_step = None;
    for k in 0..(steps_before + steps_after) {
        let t = Time::from_ms(step_ms(k) as i64);
        let (placed, sample) = ring.frame_sample_for(shape, t, [0.0; 3]).unwrap();
        let touching = if check_recontact {
            cont.at[1] <= 1e-4
        } else {
            feet_touching
        };
        let mut step_in = input.clone();
        step_in.feet_touching = touching;
        step_in.gap = if touching { 0.0 } else { cont.at[1].max(0.0) };
        let (c, _) = step_ring_point(&placed, &sample, &mut cont, &step_in, FIXED_DT);
        if k == steps_before - 1 {
            cont_contact = Some(c);
        }
        if check_recontact
            && k >= steps_before
            && cont.at[1] <= 1e-4
            && cont_recontact_step.is_none()
        {
            cont_recontact_step = Some(k - steps_before);
        }
    }

    // 另一份在变速中段（k == steps_before - 1）编码保存、解码重开。
    let mut split = init;
    for k in 0..steps_before {
        let t = Time::from_ms(step_ms(k) as i64);
        let (placed, sample) = ring.frame_sample_for(shape, t, [0.0; 3]).unwrap();
        let touching = if check_recontact {
            split.at[1] <= 1e-4
        } else {
            feet_touching
        };
        let mut step_in = input.clone();
        step_in.feet_touching = touching;
        step_in.gap = if touching { 0.0 } else { split.at[1].max(0.0) };
        step_ring_point(&placed, &sample, &mut split, &step_in, FIXED_DT);
    }
    let save_ms = step_ms(steps_before);
    let carried = Carried {
        pos: glam::DVec3::from(split.at.map(f64::from)),
        previous: glam::DVec3::from(split.at.map(f64::from)),
        vel: Vec3::from(split.velocity.map(|v| v as f32)),
        look: Look {
            yaw: 0.4,
            pitch: -0.2,
        },
    };
    let bytes = encode_ring_state(&RingSaveState {
        version: RING_NOTE_VERSION,
        ring,
        time_ms: Some(save_ms),
        dim: Some("base:main".into()),
        player: Some(SavedRingPlayer {
            carried,
            on_ground: cont_contact.is_some_and(|c| c.is_supported()),
            crouching: false,
            frame: "ring".into(),
            material: Some(input.material_b.0.clone()),
            constraint: input.constraint,
            external_gravity: [0.0; 3],
            substep_accum: 0.002,
        }),
        extensions: vec!["ext:sample_mod payload=keep_me".into()],
        migrated_from_legacy: false,
        unrecovered_fields: Vec::new(),
    });
    let restored = decode_ring_state(&bytes).unwrap();
    restored.check_dim("base:main").unwrap();
    assert!(!restored.migrated_from_legacy);
    assert_eq!(restored.time_ms, Some(save_ms));
    assert_eq!(restored.extensions, vec!["ext:sample_mod payload=keep_me"]);
    let rp = restored.player.unwrap();
    // 恢复瞬间误差检查。
    let p0 = rp.carried.pos.to_array();
    let v0 = rp.carried.vel.as_dvec3().to_array();
    let pos_err0 = (0..3)
        .map(|i| (p0[i] - split.at[i]).abs())
        .fold(0.0, f64::max);
    let vel_err0 = (0..3)
        .map(|i| (v0[i] - split.velocity[i]).abs())
        .fold(0.0, f64::max);
    assert!(pos_err0 <= 1e-4, "{label} instant pos err {pos_err0}");
    assert!(vel_err0 <= 1e-4, "{label} instant vel err {vel_err0}");

    // 接着推进 1 秒并核对首次再接触时刻。
    let mut back = Mover {
        at: p0,
        velocity: v0,
    };
    let mut back_recontact_step = None;
    for k in steps_before..(steps_before + steps_after) {
        let t = Time::from_ms(step_ms(k) as i64);
        let (placed, sample) = restored.ring.frame_sample_for(shape, t, [0.0; 3]).unwrap();
        let touching = if check_recontact {
            back.at[1] <= 1e-4
        } else {
            feet_touching
        };
        let mut step_in = input.clone();
        step_in.feet_touching = touching;
        step_in.gap = if touching { 0.0 } else { back.at[1].max(0.0) };
        step_ring_point(&placed, &sample, &mut back, &step_in, FIXED_DT);
        if check_recontact && back.at[1] <= 1e-4 && back_recontact_step.is_none() {
            back_recontact_step = Some(k - steps_before);
        }
    }
    let pos_err = (0..3)
        .map(|i| (back.at[i] - cont.at[i]).abs())
        .fold(0.0, f64::max);
    let vel_err = (0..3)
        .map(|i| (back.velocity[i] - cont.velocity[i]).abs())
        .fold(0.0, f64::max);
    assert!(pos_err <= 0.05, "{label} 1s pos err {pos_err} > 0.05");
    assert!(vel_err <= 0.05, "{label} 1s vel err {vel_err} > 0.05");
    if check_recontact {
        let diff = cont_recontact_step
            .unwrap_or(0)
            .abs_diff(back_recontact_step.unwrap_or(0));
        assert!(diff <= 2, "{label} recontact diff {diff} > 2 steps");
    }
}

#[test]
fn mid_ramp_four_regimes_match_uninterrupted_control() {
    let ring = ramping_ring();
    let stopped_ring = Ring {
        seat: Seat {
            at: [0.0, 200.0, 0.0],
            turn: Quat::IDENTITY,
        },
        drive: Drive::steady(0, 0.0, 0.0),
    };
    // (a) 稳定站立
    assert_state_roundtrip(
        "steady_stand",
        ring,
        1000,
        Mover {
            at: [10.0, 0.0, 10.5],
            velocity: [0.0; 3],
        },
        true,
        &stone_input(true),
        false,
    );
    // (b) 摩擦不足正在滑动
    assert_state_roundtrip(
        "sliding_ice",
        ring,
        1000,
        Mover {
            at: [10.0, 0.0, 14.5],
            velocity: [3.2, 0.0, 0.4],
        },
        true,
        &ice_input(true),
        false,
    );
    // (c) 向内跳起未落地
    assert_state_roundtrip(
        "inward_jump",
        ring,
        1000,
        Mover {
            at: [10.0, 0.2, 10.5],
            velocity: [0.5, 2.8, 0.0],
        },
        false,
        &stone_input(false),
        true,
    );
    // (d) 零重力漂浮
    assert_state_roundtrip(
        "zero_g_float",
        stopped_ring,
        1000,
        Mover {
            at: [10.0, 2.0, 10.5],
            velocity: [1.5, 0.3, -0.7],
        },
        false,
        &stone_input(false),
        false,
    );
}
