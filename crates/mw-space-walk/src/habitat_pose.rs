//! 旋转居住舱步进辅助：姿态子步插值与零步长时的接触探测。
use crate::convert::d3;
use crate::habitat::{resolve_player_surface, step_ring_point, zone_at, SurfaceContactInput};
use crate::habitat_constraint::{HabitatContact, SurfaceConstraint};
use glam::DVec3;
use mw_motion::{Pose, Quat};
use mw_physics::{FrameSample, MaterialId, FIXED_DT};
use mw_player::collide::supported;
use mw_player::{Medium, Player, VoxelView};
use mw_space::{Mover, Placed};

/// 在两个空间姿态之间按 `k ∈ [0, 1]` 做线性位置/速度与归一化四元数插值。
pub(crate) fn lerp_placed(a: &Placed, b: &Placed, k: f64) -> Placed {
    if k >= 1.0 - 1e-9 || a.pose == b.pose {
        return *b;
    }
    let mix = |x: f64, y: f64| x + (y - x) * k;
    let dot_q: f64 = (0..4).map(|i| a.pose.turn.0[i] * b.pose.turn.0[i]).sum();
    let sign = if dot_q < 0.0 { -1.0 } else { 1.0 };
    let q = std::array::from_fn(|i| mix(a.pose.turn.0[i] * sign, b.pose.turn.0[i]));
    let norm = q.iter().map(|v: &f64| v * v).sum::<f64>().sqrt();
    Placed {
        grid: b.grid,
        pose: Pose {
            at: std::array::from_fn(|i| mix(a.pose.at[i], b.pose.at[i])),
            turn: if norm > 1e-9 {
                Quat(q.map(|v| v / norm))
            } else {
                b.pose.turn
            },
            velocity: std::array::from_fn(|i| mix(a.pose.velocity[i], b.pose.velocity[i])),
            spin: std::array::from_fn(|i| mix(a.pose.spin[i], b.pose.spin[i])),
        },
    }
}

pub(crate) fn probe_contact(
    player: &Player,
    view: &dyn VoxelView,
    placed: &Placed,
    sample: &FrameSample,
    constraint: Option<SurfaceConstraint>,
) -> HabitatContact {
    let touching = supported(view, &player.body.aabb(&player.cfg), 0.005);
    let under = (player.body.pos - DVec3::Y * 0.05).floor().as_ivec3();
    let mat_b = view.material(under);
    let effective = resolve_player_surface(&player.cfg, &mat_b);
    let zone = zone_at(&placed.grid, player.body.pos.to_array());
    let mut mover = Mover {
        at: player.body.pos.to_array(),
        velocity: d3(player.body.vel),
    };
    let input = SurfaceContactInput {
        mass: 1.0,
        feet_touching: touching,
        gap: if touching {
            0.0
        } else {
            floor_gap(
                view,
                player.body.pos,
                constraint.map_or(1.0, |c| c.reach.max(1.0)),
            )
        },
        zone,
        material_a: MaterialId("base:player".to_owned()),
        material_b: mat_b,
        effective,
        constraint,
        wish_vel_local: None,
    };
    step_ring_point(placed, sample, &mut mover, &input, FIXED_DT).0
}

pub(crate) fn floor_gap(view: &dyn VoxelView, feet: DVec3, max_probe: f64) -> f64 {
    let cell = feet.floor().as_ivec3();
    let max_d = max_probe.ceil() as i32;
    for d in 0..=max_d {
        let c = cell - glam::IVec3::Y * d;
        if view.medium(c) == Medium::Solid {
            let top = f64::from(c.y) + f64::from(view.solid_height(c));
            return (feet.y - top).max(0.0);
        }
    }
    f64::INFINITY
}
