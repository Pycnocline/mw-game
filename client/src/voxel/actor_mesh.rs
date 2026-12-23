//! Actors drawn as simple box models.
//!
//! Plain data and pure functions like [`crate::voxel::drops`]: the play layer
//! gives each interpolated [`ActorRenderInstance`] and the resident texture
//! slot to paint it with; [`actor_meshes`] turns them into ordinary
//! [`ChunkMesh`] values grouped by chunk so the backend draws them through the
//! same dynamic path as dropped items.

use crate::voxel::actor_anim::ActorAnim;
use crate::voxel::actor_humanoid::{push_humanoid, ActorSkin};
use crate::voxel::actor_legs::{push_legs, LEG_SHARE};
use crate::voxel::actor_tip::{tip, Tip};
use crate::voxel::actors::ActorRenderInstance;
use crate::voxel::creature::{push_creature, CreatureSkin};
use crate::voxel::drops::push_box;
use crate::voxel::mesh::{ChunkMesh, MeshPart};
use crate::voxel::vehicle_mesh::{
    push_boat, push_cart, push_mount, BOAT_KIND, CART_KIND, MOUNT_KIND,
};
use crate::voxel::CHUNK;
use std::collections::BTreeMap;

/// An actor to draw: its pose, the texture slot to paint it with and light.
#[derive(Clone, Debug, PartialEq)]
pub struct ActorDraw {
    /// Interpolated pose and size.
    pub actor: ActorRenderInstance,
    /// Resident texture-array slot used for every face.
    pub tile: u16,
    /// Texture slot for the two eyes on the head's front.
    pub eye_tile: u16,
    /// Humanoid skin; `None` draws the plain box model.
    pub skin: Option<ActorSkin>,
    /// 有专门造型的生物；优先于 `skin`。
    pub creature: Option<CreatureSkin>,
    /// 整只歪多少；默认站直。
    pub tip: Tip,
    /// This frame's pose; the default stands still.
    pub anim: ActorAnim,
    /// Block light at the actor, 0..=255.
    pub block_light: u8,
    /// Sky light at the actor, 0..=255.
    pub sky_light: u8,
    /// Multiplicative red hurt-tint strength in `0.0..=1.0`.
    pub hurt: f32,
}

/// Meshes for every actor, one [`ChunkMesh`] per chunk that holds any: legs, a
/// body box, a smaller head box in front and two eyes, or a humanoid skin.
/// Give each call a larger `revision` than the last so the backend replaces them.
pub fn actor_meshes(actors: &[ActorDraw], revision: u64) -> Vec<ChunkMesh> {
    let mut by_chunk: BTreeMap<[i32; 3], ChunkMesh> = BTreeMap::new();
    for d in actors {
        let a = &d.actor;
        let key = a.pos.map(|v| (v / CHUNK as f32).floor() as i32);
        let origin = key.map(|k| (k * CHUNK) as f32);
        let mesh = by_chunk.entry(key).or_insert_with(|| ChunkMesh {
            key: key.map(i64::from),
            revision,
            ..ChunkMesh::default()
        });
        let feet = [
            a.pos[0] - origin[0],
            a.pos[1] - origin[1],
            a.pos[2] - origin[2],
        ];
        let first = mesh.opaque.vertices.len();
        push_actor(&mut mesh.opaque, feet, d);
        let yaw = d.anim.yaw.unwrap_or(a.yaw);
        tip(&mut mesh.opaque.vertices[first..], feet, yaw, d.tip);
        if d.hurt > 0.0 {
            for v in &mut mesh.opaque.vertices[first..] {
                crate::voxel::vertex::flags::apply_hurt(&mut v.ao, &mut v.flags, d.hurt);
            }
        }
    }
    by_chunk.into_values().collect()
}

/// One actor in whichever shape it has, standing upright.
fn push_actor(out: &mut MeshPart, feet: [f32; 3], d: &ActorDraw) {
    let a = &d.actor;
    let light = [d.block_light, d.sky_light];
    if let Some(creature) = &d.creature {
        push_creature(out, feet, a.yaw, &d.anim, creature, light);
        return;
    }
    if a.kind_name == BOAT_KIND {
        push_boat(out, feet, a, d.tile, light);
        return;
    }
    if a.kind_name == CART_KIND {
        push_cart(out, feet, a, d.tile, light);
        return;
    }
    if a.kind_name == MOUNT_KIND {
        push_mount(out, feet, a, d.tile, light);
        return;
    }
    if let Some(skin) = &d.skin {
        push_humanoid(out, feet, a, &d.anim, skin, light);
        return;
    }
    push_boxy(out, feet, d);
}

/// The plain animal: legs, a body, a head that turns and two eyes.
fn push_boxy(out: &mut MeshPart, feet: [f32; 3], d: &ActorDraw) {
    let a = &d.actor;
    let light = [d.block_light, d.sky_light];
    let yaw = d.anim.yaw.unwrap_or(a.yaw);
    push_legs(out, feet, a, yaw, &d.anim, d.tile, light);
    let body_h = a.height * (0.75 - LEG_SHARE);
    let body = [a.half_width, body_h / 2., a.half_width * 1.3];
    let centre = [
        feet[0],
        feet[1] + a.height * LEG_SHARE + body_h / 2.,
        feet[2],
    ];
    push_box(out, centre, body, yaw, [d.tile; 6], light);
    // Head sits ahead of the body along the yaw direction.
    let head = a.half_width * 0.7;
    let (s, c) = yaw.sin_cos();
    let reach = a.half_width * 1.3 + head * 0.5;
    let head_centre = [
        feet[0] + s * reach,
        feet[1] + a.height - head - d.anim.head_pitch * head,
        feet[2] + c * reach,
    ];
    let look = yaw + d.anim.head_yaw;
    push_box(out, head_centre, [head; 3], look, [d.tile; 6], light);
    // Two small eyes on the head's front face so facing is readable.
    let eye = head * 0.28;
    let front = head + eye * 0.4;
    let (s, c) = look.sin_cos();
    for side in [-1.0_f32, 1.0] {
        let off = side * head * 0.5;
        let eye_centre = [
            head_centre[0] + s * front + c * off,
            head_centre[1] + head * 0.25,
            head_centre[2] + c * front - s * off,
        ];
        push_box(
            out,
            eye_centre,
            [eye; 3],
            look,
            [d.eye_tile; 6],
            [255, d.sky_light],
        );
    }
}

/// Merges two dynamic mesh sets, joining the opaque parts of equal chunk keys.
pub fn merge_dynamic(mut a: Vec<ChunkMesh>, b: Vec<ChunkMesh>) -> Vec<ChunkMesh> {
    for m in b {
        match a.iter_mut().find(|x| x.key == m.key) {
            Some(x) => {
                let base = x.opaque.vertices.len() as u32;
                x.opaque.vertices.extend(m.opaque.vertices);
                x.opaque
                    .indices
                    .extend(m.opaque.indices.iter().map(|i| i + base));
            }
            None => a.push(m),
        }
    }
    a
}

#[cfg(test)]
mod tests {
    use super::*;

    fn draw(pos: [f32; 3]) -> ActorDraw {
        ActorDraw {
            actor: ActorRenderInstance {
                id: 1,
                kind_name: "base:wanderer".into(),
                pos,
                yaw: 0.0,
                half_width: 0.35,
                height: 1.2,
            },
            tile: 3,
            eye_tile: 4,
            skin: None,
            creature: None,
            tip: Tip::default(),
            anim: ActorAnim::default(),
            block_light: 0,
            sky_light: 255,
            hurt: 0.0,
        }
    }

    #[test]
    fn body_head_and_two_eyes_per_actor_grouped_by_chunk() {
        let far = (CHUNK * 2) as f32 + 1.0;
        let meshes = actor_meshes(&[draw([1.0, 1.0, 1.0]), draw([far, 1.0, 1.0])], 7);
        assert_eq!(meshes.len(), 2);
        for m in &meshes {
            assert_eq!(m.revision, 7);
            // 四条腿各三节、身子、头、两只眼。
            assert_eq!(m.opaque.vertices.len(), 16 * 24);
            assert!(m.opaque.vertices.iter().any(|v| v.tile == 4));
        }
    }

    #[test]
    fn merge_offsets_indices_of_shared_chunks() {
        let a = actor_meshes(&[draw([1.0, 1.0, 1.0])], 1);
        let b = actor_meshes(&[draw([2.0, 1.0, 2.0])], 1);
        let n = a[0].opaque.vertices.len() as u32;
        let merged = merge_dynamic(a, b);
        assert_eq!(merged.len(), 1);
        assert_eq!(merged[0].opaque.vertices.len() as u32, 2 * n);
        assert!(merged[0].opaque.indices.iter().all(|&i| i < 2 * n));
        assert!(merged[0].opaque.indices.iter().any(|&i| i >= n));
    }

    #[test]
    fn empty_input_gives_no_meshes() {
        assert!(actor_meshes(&[], 1).is_empty());
    }

    #[test]
    fn vertices_stay_inside_chunk_relative_bounds() {
        let m = &actor_meshes(&[draw([1.0, 1.0, 1.0])], 1)[0];
        for v in &m.opaque.vertices {
            assert!(v.pos[1] >= 1.0 - 0.01 && v.pos[1] <= 1.0 + 1.3);
        }
    }

    #[test]
    fn hurt_encodes_vertex_tint_without_replacing_tiles() {
        let mut d = draw([1.0, 1.0, 1.0]);
        d.hurt = 1.0;
        let m = &actor_meshes(&[d], 1)[0];
        assert!(m.opaque.vertices.iter().any(|v| v.tile == 3));
        assert!(m.opaque.vertices.iter().any(|v| v.tile == 4));
        assert!(m
            .opaque
            .vertices
            .iter()
            .all(|v| crate::voxel::vertex::flags::is_hurt(v.flags) && v.ao == 3));
    }
}
