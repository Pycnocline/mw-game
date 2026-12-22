//! 库仑接触、各向同性摩擦锥、材质配对与斜面阈值验收测试（#2482）。
use mw_physics::contact::{
    default_material_pair, normal_load_from_accel, resolve_material_pair, solve_contact,
    ContactInput,
};
use mw_physics::{
    ContactState, MaterialDef, MaterialId, MaterialPairOverride, PhysicsError, FIXED_DT, PHYSICS_HZ,
};

const DT: f32 = FIXED_DT as f32;

fn mat(name: &str) -> MaterialId {
    MaterialId::new(name).unwrap()
}

fn input_with(
    rel_vel_local: [f32; 3],
    external_tangent_impulse: [f32; 3],
    normal_load: f32,
    effective: MaterialDef,
) -> ContactInput {
    ContactInput {
        contacting: true,
        mass: 1.0,
        dt: DT,
        normal_local: [0.0, 1.0, 0.0],
        normal_load,
        rel_vel_local,
        external_tangent_impulse,
        material_a: mat("base:test_body"),
        material_b: mat("base:test_deck"),
        effective,
    }
}

fn v_len(v: [f32; 3]) -> f32 {
    (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt()
}

fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

#[test]
fn sliding_on_stationary_and_uniform_moving_deck() {
    let eff = MaterialDef {
        static_friction: 0.4,
        kinetic_friction: 0.4,
        restitution: 0.0,
    };
    for deck_vx in [0.0_f32, 10.0_f32] {
        let mut v_rel = [4.0_f32, 0.0, 0.0];
        let mut s_rel = 0.0_f32;
        let mut s_deck = 0.0_f32;
        for _ in 0..PHYSICS_HZ {
            let res = solve_contact(&input_with(v_rel, [0.0; 3], 10.0, eff)).unwrap();
            assert!(dot(res.friction_impulse, res.rel_tangent_vel) <= 1e-7);
            v_rel[0] += res.friction_impulse[0];
            s_rel += v_rel[0] * DT;
            s_deck += deck_vx * DT;
        }
        let s_outer = s_deck + s_rel;
        let v_outer = deck_vx + v_rel[0];
        assert!(v_rel[0].abs() <= 0.05, "v_rel={}", v_rel[0]);
        assert!((s_rel - 2.0).abs() <= 0.05, "s_rel={s_rel}");
        assert!(
            (s_outer - (deck_vx + 2.0)).abs() <= 0.05,
            "s_outer={s_outer}"
        );
        assert!((v_outer - deck_vx).abs() <= 0.05, "v_outer={v_outer}");
    }
}

#[test]
fn accelerating_deck_static_threshold_and_half_load() {
    let eff = MaterialDef {
        static_friction: 0.5,
        kinetic_friction: 0.3,
        restitution: 0.0,
    };
    let check = |accel: f32, load: f32| {
        let ext = [-accel * DT, 0.0, 0.0];
        let res = solve_contact(&input_with([0.0; 3], ext, load, eff)).unwrap();
        let net_accel = (ext[0] + res.friction_impulse[0]) / DT;
        (res.state, net_accel)
    };
    assert_eq!(check(4.0, 10.0).0, ContactState::Static);
    assert!(check(4.0, 10.0).1.abs() < 1e-4);
    assert_eq!(check(5.0, 10.0).0, ContactState::Static);
    assert!(check(5.0, 10.0).1.abs() < 1e-4);
    let (s8, a8) = check(8.0, 10.0);
    assert_eq!(s8, ContactState::Sliding);
    assert!((a8 - (-5.0)).abs() < 1e-3, "a8={a8}");
    // 法向载荷减半后，静摩擦上限变为 2.5，4 也会打滑。
    let (s4_half, a4_half) = check(4.0, 5.0);
    assert_eq!(s4_half, ContactState::Sliding);
    assert!((a4_half - (-2.5)).abs() < 1e-3, "a4_half={a4_half}");
}

#[test]
fn isotropic_2d_cone_rejects_diagonal_demand_above_radius() {
    let eff = MaterialDef {
        static_friction: 0.5,
        kinetic_friction: 0.3,
        restitution: 0.0,
    };
    // 需求分量 (4, 4) 合力 5.657 > 5.0。
    let ext = [-4.0 * DT, 0.0, -4.0 * DT];
    let res = solve_contact(&input_with([0.0; 3], ext, 10.0, eff)).unwrap();
    assert_eq!(res.state, ContactState::Sliding);
    let expected = 0.3 * 10.0 * DT;
    assert!((v_len(res.friction_impulse) - expected).abs() < 1e-5);
    assert!((res.friction_impulse[0] - res.friction_impulse[2]).abs() < 1e-6);
}

#[test]
fn uniform_translation_zero_load_air_and_zero_mu_produce_zero_impulse() {
    let eff = MaterialDef {
        static_friction: 0.5,
        kinetic_friction: 0.3,
        restitution: 0.0,
    };
    let rest = solve_contact(&input_with([0.0; 3], [0.0; 3], 10.0, eff)).unwrap();
    assert_eq!(rest.state, ContactState::Static);
    assert_eq!(rest.friction_impulse, [0.0; 3]);

    let zero_load = solve_contact(&input_with([3.0, 0.0, 0.0], [0.0; 3], 0.0, eff)).unwrap();
    assert_eq!(zero_load.state, ContactState::None);
    assert_eq!(zero_load.friction_impulse, [0.0; 3]);

    let mut air = input_with([3.0, 0.0, 0.0], [0.0; 3], 10.0, eff);
    air.contacting = false;
    let air_res = solve_contact(&air).unwrap();
    assert_eq!(air_res.state, ContactState::None);
    assert_eq!(air_res.normal_load, 0.0);
    assert_eq!(air_res.friction_impulse, [0.0; 3]);

    let zero_mu = MaterialDef {
        static_friction: 0.0,
        kinetic_friction: 0.0,
        restitution: 0.0,
    };
    let smooth = solve_contact(&input_with([3.0, 0.0, 0.0], [0.0; 3], 10.0, zero_mu)).unwrap();
    assert_eq!(smooth.friction_impulse, [0.0; 3]);
}

#[test]
fn invalid_parameters_return_error() {
    let good = MaterialDef {
        static_friction: 0.5,
        kinetic_friction: 0.3,
        restitution: 0.1,
    };
    let bad_load = input_with([0.0; 3], [0.0; 3], -1.0, good);
    assert!(matches!(
        solve_contact(&bad_load),
        Err(PhysicsError::InvalidValue(_))
    ));
    let nan_load = input_with([0.0; 3], [0.0; 3], f32::NAN, good);
    assert!(matches!(
        solve_contact(&nan_load),
        Err(PhysicsError::InvalidValue(_))
    ));
    let mut bad_mass = input_with([0.0; 3], [0.0; 3], 10.0, good);
    bad_mass.mass = 0.0;
    assert!(matches!(
        solve_contact(&bad_mass),
        Err(PhysicsError::InvalidValue(_))
    ));
    let mut bad_mu = input_with([0.0; 3], [0.0; 3], 10.0, good);
    bad_mu.effective.kinetic_friction = -0.1;
    assert!(matches!(
        solve_contact(&bad_mu),
        Err(PhysicsError::InvalidValue(_))
    ));
    let mut bad_vel = input_with([f32::INFINITY, 0.0, 0.0], [0.0; 3], 10.0, good);
    assert!(matches!(
        solve_contact(&bad_vel),
        Err(PhysicsError::InvalidValue(_))
    ));
    bad_vel.rel_vel_local = [0.0; 3];
    bad_vel.normal_local = [0.0; 3];
    assert!(matches!(
        solve_contact(&bad_vel),
        Err(PhysicsError::InvalidValue(_))
    ));
    assert!(matches!(
        normal_load_from_accel(1.0, [0.0, 10.0, 0.0], [0.0, 1.0, 0.0]),
        Ok(0.0)
    ));
}

#[test]
fn incline_threshold_and_no_sign_oscillation_when_stopping() {
    let g = 20.0_f32;
    let theta = 30.0_f32.to_radians();
    let tan_theta = theta.tan();
    let normal_load = g * theta.cos();
    let down_slope_accel = g * theta.sin();

    // 静摩擦大于 tan(30°)：静止保持。
    let grip = MaterialDef {
        static_friction: tan_theta + 0.05,
        kinetic_friction: tan_theta - 0.1,
        restitution: 0.0,
    };
    let held = solve_contact(&input_with(
        [0.0; 3],
        [-down_slope_accel * DT, 0.0, 0.0],
        normal_load,
        grip,
    ))
    .unwrap();
    assert_eq!(held.state, ContactState::Static);

    // 静摩擦小于 tan(30°)：打滑。
    let slick = MaterialDef {
        static_friction: tan_theta - 0.05,
        kinetic_friction: tan_theta - 0.1,
        restitution: 0.0,
    };
    let slip = solve_contact(&input_with(
        [0.0; 3],
        [-down_slope_accel * DT, 0.0, 0.0],
        normal_load,
        slick,
    ))
    .unwrap();
    assert_eq!(slip.state, ContactState::Sliding);

    // 缓坡（μk > tan θ）滑行至停稳：速度单调趋零，不发生正负交替。
    let flat_stop = MaterialDef {
        static_friction: 0.8,
        kinetic_friction: 0.7,
        restitution: 0.0,
    };
    let gentle_angle = 10.0_f32.to_radians();
    let gentle_n = g * gentle_angle.cos();
    let gentle_ext = [-g * gentle_angle.sin() * DT, 0.0, 0.0];
    let mut vx = -2.0_f32;
    for _ in 0..PHYSICS_HZ {
        let res =
            solve_contact(&input_with([vx, 0.0, 0.0], gentle_ext, gentle_n, flat_stop)).unwrap();
        let next = vx + gentle_ext[0] + res.friction_impulse[0];
        assert!(next <= 0.0, "发生越零反向：vx={vx} -> next={next}");
        assert!(next >= vx - 1e-6, "减速方向错误：vx={vx} -> next={next}");
        vx = next;
    }
    assert_eq!(vx, 0.0);
}

#[test]
fn material_pairing_default_and_override_are_order_independent() {
    let a = mat("base:stone");
    let b = mat("base:ice");
    let def_a = MaterialDef {
        static_friction: 0.81,
        kinetic_friction: 0.64,
        restitution: 0.4,
    };
    let def_b = MaterialDef {
        static_friction: 0.25,
        kinetic_friction: 0.09,
        restitution: 0.1,
    };
    let paired = default_material_pair(def_a, def_b).unwrap();
    assert!((paired.static_friction - 0.45).abs() < 1e-6);
    assert!((paired.kinetic_friction - 0.24).abs() < 1e-6);
    assert!((paired.restitution - 0.1).abs() < 1e-6);

    let ov = MaterialPairOverride {
        pair: (a.clone(), b.clone()),
        effective: MaterialDef {
            static_friction: 0.15,
            kinetic_friction: 0.1,
            restitution: 0.05,
        },
        source_pack: "test".into(),
    }
    .normalized()
    .unwrap();
    let ab = resolve_material_pair(&a, def_a, &b, def_b, std::slice::from_ref(&ov)).unwrap();
    let ba = resolve_material_pair(&b, def_b, &a, def_a, &[ov]).unwrap();
    assert_eq!(ab, ba);
    assert!((ab.static_friction - 0.15).abs() < 1e-6);
}
