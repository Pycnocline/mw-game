//! 直格舱甲板的支撑探测、材质解析与向量小工具。
use crate::convert::d3;
use crate::habitat::resolve_player_surface;
use glam::{DVec3, IVec3, Vec2};
use mw_physics::contact::{
    normal_load_from_accel, resolve_material_pair, solve_contact, ContactInput,
};
use mw_physics::{
    frame_accel, ContactResult, FrameSample, MaterialDef, MaterialId, MaterialPairOverride,
    FIXED_DT,
};
use mw_player::collide::{supported, Aabb};
use mw_player::{Medium, Player, VoxelView};

/// 直格舱甲板法线（随体格子坐标 `+Y`）。
pub(crate) const DECK_NORMAL: [f32; 3] = [0.0, 1.0, 0.0];

pub(crate) fn probe_contact(
    player: &mut Player,
    view: &dyn VoxelView,
    sample: &FrameSample,
    overrides: &[MaterialPairOverride],
) -> Option<ContactResult> {
    let aabb = player.body.aabb(&player.cfg);
    let touching = supported(view, &aabb, 0.005);
    let a_frame = frame_accel(sample, player.body.pos.to_array(), d3(player.body.vel));
    let normal_load = if touching && player.body.vel.y <= 1e-6 {
        load_from_accel(a_frame)
    } else {
        0.0
    };
    let on_deck = touching && normal_load > 0.0;
    player.body.on_ground = on_deck;
    if !on_deck {
        player.body.contact = None;
        return None;
    }
    let mat_b = view.material(deck_cell(view, &aabb));
    let effective = resolve_surface(player, &mat_b, overrides);
    let res = solve_contact(&ContactInput {
        contacting: true,
        mass: 1.0,
        dt: FIXED_DT as f32,
        normal_local: DECK_NORMAL,
        normal_load,
        rel_vel_local: [player.body.vel.x, 0.0, player.body.vel.z],
        external_tangent_impulse: [0.0; 3],
        material_a: MaterialId("base:player".to_owned()),
        material_b: mat_b,
        effective,
    })
    .ok();
    player.body.contact = res.clone();
    res
}

pub(crate) fn resolve_surface(
    player: &Player,
    mat_b: &MaterialId,
    overrides: &[MaterialPairOverride],
) -> MaterialDef {
    if overrides.is_empty() {
        return resolve_player_surface(&player.cfg, mat_b);
    }
    let player_id = MaterialId("base:player".to_owned());
    let ground_def = player.cfg.surface_material(mat_b);
    resolve_material_pair(
        &player_id,
        player.cfg.player_material,
        mat_b,
        ground_def,
        overrides,
    )
    .unwrap_or(ground_def)
}

pub(crate) fn deck_cell(view: &dyn VoxelView, aabb: &Aabb) -> IVec3 {
    let mid = DVec3::new(
        (aabb.min.x + aabb.max.x) * 0.5,
        aabb.min.y - 0.05,
        (aabb.min.z + aabb.max.z) * 0.5,
    )
    .floor()
    .as_ivec3();
    if view.medium(mid) == Medium::Solid {
        return mid;
    }
    let lo = DVec3::new(aabb.min.x, aabb.min.y - 0.05, aabb.min.z)
        .floor()
        .as_ivec3();
    let hi = DVec3::new(aabb.max.x, aabb.min.y - 0.05, aabb.max.z)
        .floor()
        .as_ivec3();
    for x in lo.x..=hi.x {
        for z in lo.z..=hi.z {
            let c = IVec3::new(x, mid.y, z);
            if view.medium(c) == Medium::Solid {
                return c;
            }
        }
    }
    mid
}

pub(crate) fn load_from_accel(a_frame: [f64; 3]) -> f32 {
    normal_load_from_accel(1.0, a_frame.map(|v| v as f32), DECK_NORMAL).unwrap_or(0.0)
}

pub(crate) fn toward_2d(cur: Vec2, target: Vec2, max: f32) -> Vec2 {
    let d = target - cur;
    let len = d.length();
    if len <= max {
        target
    } else {
        cur + d / len * max
    }
}

pub(crate) fn toward_f(cur: f32, target: f32, max: f32) -> f32 {
    cur + (target - cur).clamp(-max, max)
}
