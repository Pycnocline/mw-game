//! #2668 飞船穿环惯性验收测试（轴心、偏心、外侧、正反转与中途变速）。
use mw_motion::{Pose, Quat};
use mw_physics::{MaterialDef, MaterialId, UniformGravity};
use mw_vehicle::{Cell, Grid, Ground, RingDeck, Tune, World};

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

fn ring_deck_at(omega_z: f64, r_in: f64) -> RingDeck {
    let mat = MaterialDef {
        static_friction: 0.9,
        kinetic_friction: 0.75,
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

fn fly_route(x: f64, omega_mode: Option<f64>, flip_midflight: bool, init_spin: [f64; 3]) -> Pose {
    let mut w = vacuum_world();
    let id = w
        .add(
            single_cell_craft(),
            &Pose {
                at: [x - 0.5, -0.5, -30.0],
                turn: Quat::IDENTITY,
                velocity: [0.0, 0.0, 10.0],
                spin: init_spin,
            },
        )
        .unwrap();
    let r_in = 50.0;
    for step in 0..360 {
        if let Some(omega) = omega_mode {
            let cur_omega = if flip_midflight && step >= 180 {
                -omega
            } else {
                omega
            };
            w.set_ring_decks(vec![ring_deck_at(cur_omega, r_in)]);
        } else {
            w.clear_ring_decks();
        }
        w.step(&EmptyGround);
        assert!(
            w.last_deck_contacts().is_empty(),
            "穿环无净空侵占时不应产生接触：x={x}, step={step}, {:?}",
            w.last_deck_contacts()
        );
    }
    w.pose(id).unwrap()
}

#[test]
fn ship_fly_through_keeps_exact_inertia_across_axial_offcenter_and_exterior_routes() {
    let r_in = 50.0;
    for x in [0.0, r_in - 8.0, r_in + 15.0] {
        let base = fly_route(x, None, false, [0.0; 3]);
        assert!((base.at[0] - (x - 0.5)).abs() < 1e-3 && (base.at[1] + 0.5).abs() < 1e-3);
        assert!((base.at[2] - 30.0).abs() < 0.05 && base.spin.iter().all(|s| s.abs() < 1e-6));
        for (omega, flip) in [
            (Some(0.0), false),
            (Some(0.2), false),
            (Some(-0.2), false),
            (Some(0.2), true),
        ] {
            let got = fly_route(x, omega, flip, [0.0; 3]);
            for i in 0..3 {
                assert!(
                    (got.at[i] - base.at[i]).abs() < 1e-5
                        && (got.velocity[i] - base.velocity[i]).abs() < 1e-5
                );
                assert!((got.spin[i] - base.spin[i]).abs() < 1e-6);
            }
            assert!((0..4).all(|i| (got.turn.0[i] - base.turn.0[i]).abs() < 1e-6));
        }
    }

    // 非零初始自旋穿环同样与无环基线完全一致。
    let spin0 = [0.1, -0.3, 0.2];
    let base_spin = fly_route(r_in - 8.0, None, false, spin0);
    let got_spin = fly_route(r_in - 8.0, Some(0.25), true, spin0);
    for i in 0..3 {
        assert!((got_spin.at[i] - base_spin.at[i]).abs() < 1e-5);
        assert!((got_spin.velocity[i] - base_spin.velocity[i]).abs() < 1e-5);
        assert!((got_spin.spin[i] - base_spin.spin[i]).abs() < 1e-6);
    }
}
