//! #2668 旋转内甲板差速摩擦着陆、独立质点 ODE 对照、甲板急加速打滑与离地脱离验收测试。
use mw_motion::{Pose, Quat};
use mw_physics::{ContactState, MaterialDef, MaterialId, UniformGravity};
use mw_vehicle::{Cell, CraftId, Grid, Ground, RingDeck, Tune, World};

const DT: f32 = 1.0 / 60.0;

struct EmptyGround;

impl Ground for EmptyGround {
    fn solid(&self, _: [i32; 3]) -> bool {
        false
    }
    fn toughness(&self, _: [i32; 3]) -> f32 {
        0.0
    }
    fn water(&self, _: [i32; 3], _: i32) -> Option<f32> {
        None
    }
}

fn vacuum_world() -> World {
    let tune = Tune {
        gravity: 0.0,
        air: 0.0,
        water: 0.0,
        water_damp: 0.0,
        break_craft: false,
        break_ground: false,
        ..Tune::default()
    };
    let mut w = World::new(DT, tune);
    w.set_gravity_field(UniformGravity::zero());
    w
}

fn single_cell_craft() -> Grid {
    let mut g = Grid::new();
    g.set([0, 0, 0], Cell::block(1.0, 100.0));
    g
}

fn sled_craft(width_x: i32, len_z: i32) -> Grid {
    let mut g = Grid::new();
    for x in 0..width_x {
        for z in 0..len_z {
            g.set([x, 0, z], Cell::block(1.0, 100.0));
        }
    }
    g
}

fn ring_deck_at(omega_z: f64, r_in: f64, mu_s: f32, mu_k: f32) -> RingDeck {
    let mat = MaterialDef {
        static_friction: mu_s,
        kinetic_friction: mu_k,
        restitution: 0.0,
    };
    RingDeck::with_effective_material(
        Pose {
            at: [0.0; 3],
            turn: Quat::IDENTITY,
            velocity: [0.0; 3],
            spin: [0.0, 0.0, omega_z],
        },
        r_in,
        15.0,
        12.0,
        MaterialId("test:ring_deck".into()),
        mat,
    )
}

fn spawn_on_inner_wall(
    w: &mut World,
    grid: Grid,
    r_in: f64,
    v_foot_tan: f64,
    omega: f64,
) -> CraftId {
    w.add(
        grid,
        &Pose {
            at: [r_in - 1.0, -0.5, -0.5],
            turn: Quat::IDENTITY,
            velocity: [omega * 0.5, v_foot_tan - omega, 0.0],
            spin: [0.0, 0.0, omega],
        },
    )
    .unwrap()
}

#[test]
fn landing_slides_with_coulomb_friction_matches_point_ode_and_never_snaps() {
    let r_in = 50.0;
    let omega = 0.2;
    let v_deck = omega * r_in;

    let run_point = |v0: f64, mu: f32| -> (usize, f64, f64) {
        let mut w = vacuum_world();
        let id = spawn_on_inner_wall(&mut w, single_cell_craft(), r_in, v0, 0.0);
        w.set_ring_decks(vec![ring_deck_at(omega, r_in, mu, mu)]);
        let (mut rel_slip, mut first_v_diff, mut sync_step) = (0.0, 0.0, 0usize);
        for step in 1..=360 {
            w.step(&EmptyGround);
            let oc = w.origin_and_center(id).unwrap();
            let r = oc.center[0].hypot(oc.center[1]);
            let v_t = (-oc.center[1] * oc.center_vel[0] + oc.center[0] * oc.center_vel[1]) / r;
            let v_rel = v_t - v_deck;
            if step == 1 {
                first_v_diff = v_rel;
            }
            rel_slip += v_rel * f64::from(DT);
            if sync_step == 0
                && w.last_deck_contacts()
                    .iter()
                    .any(|c| c.state == ContactState::Static)
            {
                sync_step = step;
            }
        }
        (sync_step, first_v_diff, rel_slip)
    };

    let mut w_match = vacuum_world();
    let id_match = spawn_on_inner_wall(&mut w_match, single_cell_craft(), r_in, v_deck, omega);
    w_match.set_ring_decks(vec![ring_deck_at(omega, r_in, 0.4, 0.4)]);
    w_match.step(&EmptyGround);
    let max_jf: f64 = w_match
        .last_deck_contacts()
        .iter()
        .map(|c| c.friction_impulse[0].hypot(c.friction_impulse[1]))
        .fold(0.0, f64::max);
    assert!(
        max_jf < 1e-3,
        "同速着陆不应有额外切向冲量：jf={max_jf}, craft={id_match:?}"
    );

    let (s_slow, first_slow, slip_slow) = run_point(8.0, 0.4);
    let (s_fast, first_fast, slip_fast) = run_point(12.0, 0.4);
    assert!(first_slow < -1.9 && s_slow > 60 && slip_slow < -1.0);
    assert!(first_fast > 1.9 && s_fast > 60 && slip_fast > 1.0);

    let point_ode = |v0: f64, mu_k: f64| -> (f64, f64) {
        let (mut v, mut t, mut slip) = (v0, 0.0, 0.0);
        let dt = f64::from(DT);
        while (v - v_deck).abs() > 1e-3 && t < 10.0 {
            let dv = mu_k * (v * v / r_in) * dt * (v_deck - v).signum();
            if dv.abs() >= (v_deck - v).abs() {
                let frac = (v_deck - v).abs() / dv.abs();
                slip += 0.5 * (v - v_deck) * (dt * frac);
                t += dt * frac;
                break;
            }
            slip += ((v + 0.5 * dv) - v_deck) * dt;
            v += dv;
            t += dt;
        }
        (t, slip)
    };
    let (t_ode_slow, slip_ode_slow) = point_ode(8.0, 0.4);
    let (t_ode_fast, slip_ode_fast) = point_ode(12.0, 0.4);
    assert!((t_ode_slow - 3.125).abs() < 0.02 && (slip_ode_slow + 3.357).abs() < 0.05);
    assert!((t_ode_fast - 2.083).abs() < 0.02 && (slip_ode_fast - 1.957).abs() < 0.05);

    let (s_low_mu, _, slip_low_mu) = run_point(8.0, 0.2);
    assert!(s_low_mu == 0 || s_low_mu > s_slow);
    assert!(slip_low_mu < slip_slow);

    let mut w0 = vacuum_world();
    let id0 = spawn_on_inner_wall(&mut w0, single_cell_craft(), r_in, 8.0, 0.0);
    w0.set_ring_decks(vec![ring_deck_at(omega, r_in, 0.0, 0.0)]);
    for _ in 0..60 {
        w0.step(&EmptyGround);
        assert!(w0
            .last_deck_contacts()
            .iter()
            .all(|c| c.friction_impulse.iter().all(|v| v.abs() < 1e-6)));
    }
    let oc0 = w0.origin_and_center(id0).unwrap();
    let r0 = oc0.center[0].hypot(oc0.center[1]);
    let vt0 = (-oc0.center[1] * oc0.center_vel[0] + oc0.center[0] * oc0.center_vel[1]) / r0;
    assert!((vt0 - 8.0).abs() < 0.05);

    let mut w_sled = vacuum_world();
    let pose = Pose {
        at: [r_in - 2.0, -0.5, -1.5],
        turn: Quat::IDENTITY,
        velocity: [0.0, 6.0, 0.0],
        spin: [0.0; 3],
    };
    let id_sled = w_sled.add(sled_craft(2, 3), &pose).unwrap();
    w_sled.set_ring_decks(vec![ring_deck_at(omega, r_in, 0.4, 0.4)]);
    for _ in 0..5 {
        w_sled.step(&EmptyGround);
    }
    assert!(w_sled.pose(id_sled).unwrap().spin[2].abs() > 1e-4);
}

#[test]
fn deck_acceleration_breaks_static_friction_and_liftoff_releases_drag() {
    let r_in = 50.0;
    let omega = 0.2;
    let mut w = vacuum_world();
    let id = spawn_on_inner_wall(&mut w, single_cell_craft(), r_in, omega * r_in, omega);
    w.set_ring_decks(vec![ring_deck_at(omega, r_in, 0.2, 0.15)]);
    w.step(&EmptyGround);
    assert!(w
        .last_deck_contacts()
        .iter()
        .filter(|c| c.normal_impulse > 0.0)
        .all(|c| c.state == ContactState::Static));

    w.set_ring_decks(vec![ring_deck_at(0.6, r_in, 0.2, 0.15)]);
    w.step(&EmptyGround);
    assert!(w
        .last_deck_contacts()
        .iter()
        .any(|c| c.state == ContactState::Sliding));

    let leave = Pose {
        at: [r_in - 3.0, 0.0, 0.0],
        turn: Quat::IDENTITY,
        velocity: [-2.0, 9.0, 0.0],
        spin: [0.0; 3],
    };
    w.set_pose(id, &leave).unwrap();
    for _ in 0..20 {
        w.step(&EmptyGround);
        assert!(w.last_deck_contacts().is_empty());
    }
    let after = w.origin_and_center(id).unwrap();
    assert!((after.center_vel[0] + 2.0).abs() < 1e-5 && (after.center_vel[1] - 9.0).abs() < 1e-5);
}
