//! 重力场、自由落体、固定步时钟与观察频率无关性验收测试（#2481）。
use mw_motion::{Pose, Quat};
use mw_physics::{
    canonical_pair, frame_accel, frame_accel_general, frame_sample_from_pose, free_fall_accel,
    integrate_step_local, DimensionId, ForceRequest, FrameSample, GravityField, GravitySample,
    GravityTable, MaterialDef, MaterialId, MaterialPairOverride, PhysicsError, StepClock,
    UniformGravity, DEFAULT_BASE_GRAVITY, FIXED_DT, PHYSICS_HZ, STEPS_PER_TICK_50MS, TICK_MS_50,
};

fn max_diff(a: [f64; 3], b: [f64; 3]) -> f64 {
    (0..3).map(|i| (a[i] - b[i]).abs()).fold(0.0_f64, f64::max)
}

#[test]
fn free_fall_g10_two_masses_and_moving_frame_equivalence() {
    let field = UniformGravity::with_accel([0.0, -10.0, 0.0]).expect("valid test gravity");
    let g_sample = field.sample("base:overworld", [0.0; 3], 0);
    let stationary = FrameSample::stationary(0, g_sample.accel);
    assert!(stationary.is_stationary());

    let masses = [1.0, 7.5];
    let mut final_states = Vec::new();
    for mass in masses {
        let a = free_fall_accel(&g_sample, mass).expect("positive finite mass");
        let s = FrameSample::stationary(0, a);
        assert_eq!(frame_accel(&s, [3.0, 12.0, -5.0], [1.0, -2.0, 0.5]), a);
        assert_eq!(
            frame_accel_general(&s, [3.0, 12.0, -5.0], [1.0, -2.0, 0.5]).total,
            a
        );
        let mut r = [0.0; 3];
        let mut v = [0.0; 3];
        for _ in 0..60 {
            integrate_step_local(&s, &mut r, &mut v, FIXED_DT);
        }
        assert!((r[1] - (-1.25)).abs() <= 0.05, "dy = {}", r[1]);
        assert!((v[1] - (-5.0)).abs() <= 0.01, "vy = {}", v[1]);
        assert_eq!(r[0], 0.0);
        assert_eq!(r[2], 0.0);
        final_states.push((r, v));
    }
    assert_eq!(final_states[0], final_states[1]);

    // 沿 +X 匀速 10 格/秒的参考系表示同一轨迹，逐步换回外层应与静止系完全对齐。
    let mut r_stat = [0.0; 3];
    let mut v_stat = [0.0; 3];
    let mut r_mov = [0.0; 3];
    let mut v_mov = [-10.0, 0.0, 0.0];
    let mut clock = StepClock::new(0);
    for _ in 0..60 {
        let t = clock.elapsed_secs();
        let pose = Pose {
            at: [10.0 * t, 0.0, 0.0],
            turn: Quat::IDENTITY,
            velocity: [10.0, 0.0, 0.0],
            spin: [0.0; 3],
        };
        let moving =
            frame_sample_from_pose(clock.time_ms(), &pose, g_sample.accel, [0.0; 3], [0.0; 3]);
        integrate_step_local(&stationary, &mut r_stat, &mut v_stat, FIXED_DT);
        integrate_step_local(&moving, &mut r_mov, &mut v_mov, FIXED_DT);
        clock.advance_one();

        let t_next = clock.elapsed_secs();
        let pose_next = Pose {
            at: [10.0 * t_next, 0.0, 0.0],
            turn: Quat::IDENTITY,
            velocity: [10.0, 0.0, 0.0],
            spin: [0.0; 3],
        };
        let outer_pos = pose_next.point_out(r_mov);
        let outer_vel = [
            pose_next.velocity[0] + v_mov[0],
            pose_next.velocity[1] + v_mov[1],
            pose_next.velocity[2] + v_mov[2],
        ];
        assert!(max_diff(outer_pos, r_stat) <= 1e-12);
        assert!(max_diff(outer_vel, v_stat) <= 1e-12);
    }
}

#[test]
fn shared_gravity_sample_is_mass_independent_across_adapters() {
    struct TestAdapter {
        name: &'static str,
        mass: f64,
    }
    let adapters = [
        TestAdapter {
            name: "player",
            mass: 1.0,
        },
        TestAdapter {
            name: "drop",
            mass: 0.1,
        },
        TestAdapter {
            name: "actor",
            mass: 3.2,
        },
        TestAdapter {
            name: "vehicle",
            mass: 45.0,
        },
    ];
    let mut table = GravityTable::default();
    table.set_dimension(
        "pack:low_moon",
        UniformGravity::new(DEFAULT_BASE_GRAVITY, 0.16, [0.0, -1.0, 0.0]).expect("valid moon"),
    );
    table.set_dimension(
        "pack:heavy_rock",
        UniformGravity::new(DEFAULT_BASE_GRAVITY, 1.5, [0.0, -1.0, 0.0]).expect("valid rock"),
    );
    table.set_dimension("pack:orbit", UniformGravity::zero());

    let ow: GravitySample = table.sample("base:overworld", [10.0, 64.0, -4.0], 250);
    assert_eq!(ow.time_ms, 250);
    assert_eq!(ow.accel, [0.0, -20.0, 0.0]);
    for a in &adapters {
        let accel = free_fall_accel(&ow, a.mass).expect("valid mass");
        assert_eq!(accel, ow.accel, "adapter {} differed", a.name);
    }

    assert!((table.sample("pack:low_moon", [0.0; 3], 0).accel[1] - (-3.2)).abs() <= 1e-12);
    assert!((table.sample("pack:heavy_rock", [0.0; 3], 0).accel[1] - (-30.0)).abs() <= 1e-12);
    assert_eq!(table.sample("pack:orbit", [0.0; 3], 0).accel, [0.0; 3]);
    assert_eq!(
        table.sample("unknown:dim", [0.0; 3], 0).accel,
        [0.0, -20.0, 0.0]
    );

    let frame = FrameSample::stationary(ow.time_ms, ow.accel);
    assert_eq!(frame.time_ms, 250);
    assert_eq!(frame.gravity_local, ow.accel);
}

#[test]
fn step_clock_aligns_with_50ms_and_is_observation_rate_invariant() {
    assert_eq!(PHYSICS_HZ, 120);
    assert_eq!(STEPS_PER_TICK_50MS, 6);
    assert_eq!(TICK_MS_50, 50);

    // 6 步精确等于 50 ms；长时运行 1000 小时后仍零小数漂移。
    let mut clock = StepClock::new(0);
    for _ in 0..STEPS_PER_TICK_50MS {
        clock.advance_one();
    }
    assert_eq!(clock.time_ms(), 50);
    assert_eq!(clock.time().part, 0.0);

    let steps_1000h = 1000_u64 * 3600 * PHYSICS_HZ;
    let t = clock.time_at_step(steps_1000h);
    assert_eq!(t.ms, 1000 * 3600 * 1000);
    assert_eq!(t.part, 0.0);

    // 同一固定物理步，在 30、60、144 Hz 下轮询到 1500 ms 时输出完全一致。
    let run_at_observe_hz = |hz: u64| {
        let mut c = StepClock::new(0);
        let mut r = [0.0; 3];
        let mut v = [2.0, 5.0, -1.0];
        let s = FrameSample {
            time_ms: 0,
            origin: [0.0; 3],
            gravity_local: [0.0, -10.0, 0.0],
            origin_accel_local: [0.5, 0.0, 0.0],
            spin_local: [0.0, 0.0, 0.2],
            spin_accel_local: [0.0, 0.0, 0.01],
        };
        let mut frame = 0_u64;
        loop {
            frame += 1;
            let now_ms = (frame * 1000 / hz).min(1500);
            let steps = c.step_to_ms(now_ms);
            for _ in 0..steps {
                integrate_step_local(&s, &mut r, &mut v, FIXED_DT);
            }
            if now_ms == 1500 {
                return (c.step_index(), r, v);
            }
        }
    };
    let r30 = run_at_observe_hz(30);
    let r60 = run_at_observe_hz(60);
    let r144 = run_at_observe_hz(144);
    assert_eq!(r30, r60);
    assert_eq!(r60, r144);
    assert_eq!(r30.0, 180);

    // 重置起点不产生补步积压。
    clock.reset_to_ms(10_000);
    assert_eq!(clock.step_index(), 0);
    assert_eq!(clock.time_ms(), 10_000);
    assert_eq!(clock.step_to_ms(9_000), 0);
}

#[test]
fn contract_types_validate_inputs() {
    let stone = MaterialId::new("base:stone").expect("valid id");
    let ice = MaterialId::new("base:ice").expect("valid id");
    assert_eq!(stone.as_str(), "base:stone");
    assert!(MaterialId::new("").is_err());
    assert!(MaterialId::new(" base:bad").is_err());
    assert!(DimensionId::new("").is_err());
    assert_eq!(
        canonical_pair(stone.clone(), ice.clone()),
        (ice.clone(), stone.clone())
    );

    let def = MaterialDef {
        static_friction: 0.7,
        kinetic_friction: 0.5,
        restitution: 0.1,
    };
    assert!(def.validate().is_ok());
    assert!(matches!(
        MaterialDef {
            static_friction: -0.1,
            ..def
        }
        .validate(),
        Err(PhysicsError::InvalidValue(_))
    ));
    assert!(matches!(
        MaterialDef {
            kinetic_friction: f32::NAN,
            ..def
        }
        .validate(),
        Err(PhysicsError::InvalidValue(_))
    ));
    assert!(matches!(
        MaterialDef {
            restitution: 1.5,
            ..def
        }
        .validate(),
        Err(PhysicsError::InvalidValue(_))
    ));

    let ov = MaterialPairOverride {
        pair: (stone.clone(), ice.clone()),
        effective: def,
        source_pack: "base".into(),
    }
    .normalized()
    .expect("valid override");
    assert_eq!(ov.pair, (ice, stone));

    let req = ForceRequest::Impulse {
        target_id: 42,
        caller_pack: "base".into(),
        op_seq: 1,
        at_local: None,
        impulse_local: [0.0, 5.0, 0.0],
    };
    assert!(matches!(req, ForceRequest::Impulse { target_id: 42, .. }));

    let g_sample = UniformGravity::overworld().sample("base:overworld", [0.0; 3], 0);
    assert!(free_fall_accel(&g_sample, 0.0).is_err());
    assert!(free_fall_accel(&g_sample, -2.0).is_err());
    assert!(free_fall_accel(&g_sample, f64::INFINITY).is_err());
    assert!(UniformGravity::with_accel([f64::NAN, 0.0, 0.0]).is_err());
    assert!(UniformGravity::new(20.0, 1.0, [0.0; 3]).is_err());
    assert!(FrameSample::stationary(0, [f64::INFINITY, 0.0, 0.0])
        .validate()
        .is_err());
}
