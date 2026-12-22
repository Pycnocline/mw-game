//! #2483 独立圆筒与外甲板约束验收测试（不更改标准大环尺寸）。
use mw_physics::{ContactState, FrameSample, MaterialDef, MaterialId, FIXED_DT};
use mw_ring::Zone;
use mw_space_walk::{step_rotating_point, ForceSource, SurfaceConstraint, SurfaceContactInput};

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

fn sample_spin(omega_z: f64, alpha_z: f64) -> FrameSample {
    FrameSample {
        time_ms: 0,
        origin: [0.0; 3],
        gravity_local: [0.0; 3],
        origin_accel_local: [0.0; 3],
        spin_local: [0.0, 0.0, omega_z],
        spin_accel_local: [0.0, 0.0, alpha_z],
    }
}

fn cyl_input(
    feet_touching: bool,
    zone: Zone,
    mat: (MaterialId, MaterialId, MaterialDef),
    constraint: Option<SurfaceConstraint>,
) -> SurfaceContactInput {
    SurfaceContactInput {
        mass: 1.0,
        feet_touching,
        gap: 0.0,
        zone,
        material_a: mat.0,
        material_b: mat.1,
        effective: mat.2,
        constraint,
        wish_vel_local: None,
    }
}

#[test]
fn cylinder_coriolis_loads_euler_friction_and_zero_spin_no_drag() {
    let r = 50.0;
    let omega = 0.2;
    let sample = sample_spin(omega, 0.0);
    let up = [-1.0, 0.0, 0.0];

    for (v_rel, want_load) in [(0.0, 2.0), (2.0, 2.88), (-2.0, 1.28)] {
        let mut pos = [r, 0.0, 0.0];
        let mut vel = [0.0, v_rel, 0.0];
        let curv = v_rel * v_rel / r;
        let inp = cyl_input(true, Zone::Inner, stone_mat(), None);
        let (c, _) = step_rotating_point(&sample, &mut pos, &mut vel, up, curv, &inp, FIXED_DT);
        assert!(
            (c.normal_load_per_mass - want_load).abs() < 1e-6,
            "v_rel={v_rel}: got {}, want {want_load}",
            c.normal_load_per_mass
        );
    }

    // 瞬时角加速度 0.01 需要切向加速度 0.5；μs=0.4 可跟随，μs=0.1 会滑。
    let s_accel = sample_spin(omega, 0.01);
    let (mut p_hold, mut v_hold) = ([r, 0.0, 0.0], [0.0; 3]);
    let (c_hold, _) = step_rotating_point(
        &s_accel,
        &mut p_hold,
        &mut v_hold,
        up,
        0.0,
        &cyl_input(true, Zone::Inner, mat_with(0.4, 0.3), None),
        FIXED_DT,
    );
    assert_eq!(c_hold.state, ContactState::Static);
    assert!(v_hold[1].abs() < 1e-9);

    let (mut p_slip, mut v_slip) = ([r, 0.0, 0.0], [0.0; 3]);
    let (c_slip, _) = step_rotating_point(
        &s_accel,
        &mut p_slip,
        &mut v_slip,
        up,
        0.0,
        &cyl_input(true, Zone::Inner, mat_with(0.1, 0.05), None),
        FIXED_DT,
    );
    assert_eq!(c_slip.state, ContactState::Sliding);
    assert!(v_slip[1] < -1e-4, "应相对落后打滑：{v_slip:?}");

    // 零转速且无预压时不得凭空带人起转。
    let s_zero = sample_spin(0.0, 0.01);
    let (mut p_free, mut v_free) = ([r, 0.0, 0.0], [0.0; 3]);
    let (c_free, _) = step_rotating_point(
        &s_zero,
        &mut p_free,
        &mut v_free,
        up,
        0.0,
        &cyl_input(true, Zone::Inner, mat_with(0.9, 0.8), None),
        FIXED_DT,
    );
    assert_eq!(c_free.normal_load_per_mass, 0.0);
    assert_eq!(c_free.state, ContactState::None);
    assert_eq!(c_free.friction_impulse, [0.0; 3]);
}

#[test]
fn cylinder_inward_jump_leads_marker_and_mirrors_on_reverse_spin() {
    let r = 50.0;
    let lead_for = |omega: f64| {
        let sample = sample_spin(omega, 0.0);
        let mut pos = [r, 0.0, 0.0];
        let mut vel = [-2.0, 0.0, 0.0];
        let inp = cyl_input(false, Zone::Inner, stone_mat(), None);
        let mut steps = 0usize;
        loop {
            steps += 1;
            let (c, _) = step_rotating_point(
                &sample,
                &mut pos,
                &mut vel,
                [-1.0, 0.0, 0.0],
                0.0,
                &inp,
                FIXED_DT,
            );
            assert_eq!(c.normal_load_per_mass, 0.0);
            if steps > 10 && pos[0].hypot(pos[1]) >= r {
                break;
            }
            assert!(steps < 500, "未能落回内壁");
        }
        let t = steps as f64 * FIXED_DT;
        let land_angle = pos[1].atan2(pos[0]);
        (t, r * land_angle)
    };

    let (t_fwd, lead_fwd) = lead_for(0.2);
    let (t_rev, lead_rev) = lead_for(-0.2);
    assert!((t_fwd - 1.9231).abs() <= 2.0 * FIXED_DT, "t_fwd={t_fwd}");
    assert!((lead_fwd - 0.509).abs() <= 0.05, "lead_fwd={lead_fwd}");
    assert!((t_rev - 1.9231).abs() <= 2.0 * FIXED_DT, "t_rev={t_rev}");
    assert!((lead_rev + 0.509).abs() <= 0.05, "lead_rev={lead_rev}");
}

#[test]
fn outer_deck_detaches_without_constraint_and_releases_immediately_when_unpowered() {
    let omega = 0.2;
    let r = 50.0;
    let sample = sample_spin(omega, 0.0);
    let outer_up = [1.0, 0.0, 0.0];

    let (mut p_out, mut v_out) = ([r, 0.0, 0.0], [0.0; 3]);
    let inp_none = cyl_input(true, Zone::Outer, stone_mat(), None);
    for _ in 0..60 {
        let (c, _) = step_rotating_point(
            &sample, &mut p_out, &mut v_out, outer_up, 0.0, &inp_none, FIXED_DT,
        );
        assert_eq!(c.normal_load_per_mass, 0.0);
        assert_eq!(c.force_source, Some(ForceSource::Unsupported));
    }
    assert!(p_out[0].hypot(p_out[1]) > r + 0.2, "应脱离外甲板");

    let boots = SurfaceConstraint::mag_boots(10.0, 0.5);
    let (mut p_mag, mut v_mag) = ([r, 0.0, 0.0], [0.0; 3]);
    let (c_on, _) = step_rotating_point(
        &sample,
        &mut p_mag,
        &mut v_mag,
        outer_up,
        0.0,
        &cyl_input(true, Zone::Outer, stone_mat(), Some(boots)),
        FIXED_DT,
    );
    assert!(c_on.is_supported() && c_on.constrained);
    assert_eq!(c_on.force_source, Some(ForceSource::ExplicitConstraint));
    assert!((c_on.normal_load_per_mass - 8.0).abs() < 1e-6);

    let mut off = boots;
    off.powered = false;
    let (c_off, _) = step_rotating_point(
        &sample,
        &mut p_mag,
        &mut v_mag,
        outer_up,
        0.0,
        &cyl_input(true, Zone::Outer, stone_mat(), Some(off)),
        FIXED_DT,
    );
    assert_eq!(c_off.normal_load_per_mass, 0.0);
    assert!(!c_off.constrained && !c_off.is_supported());

    // 靠近转轴的自由物体（离甲板 49.9 格）不被直接吸向甲板。
    let (mut p_axis, mut v_axis) = ([0.1, 0.0, 0.0], [0.0; 3]);
    let mut inp_axis = cyl_input(false, Zone::Inner, stone_mat(), Some(boots));
    inp_axis.gap = r - 0.1;
    let (c_axis, _) = step_rotating_point(
        &sample,
        &mut p_axis,
        &mut v_axis,
        [-1.0, 0.0, 0.0],
        0.0,
        &inp_axis,
        FIXED_DT,
    );
    assert!(!c_axis.constrained && c_axis.normal_load_per_mass == 0.0);
    assert!(p_axis[0].hypot(p_axis[1]) < 0.2);
}
