//! Bridge from the voxel world core to renderer data. Field for field: the
//! world mesher already emits the renderer's face order, flags and AO scale.
use crate::voxel::convert::{to_part, RawVertex};
use crate::voxel::mesh::{ChunkMesh, MeshPart};
use mw_world::mesh::{ChunkMesh as WorldMesh, MeshData};
use mw_world::{BlockId, BlockRegistry, ChunkPos};

/// Logical texture ids are 32-bit in the world core, the renderer vertex keeps a
/// 16-bit resident slot. Ids that do not fit become slot 0, the missing-texture
/// tile. A renderer with a resident-slot table uses [`chunk_mesh_with`].
pub fn narrow_slot(texture: u32) -> u16 {
    u16::try_from(texture).unwrap_or(0)
}

fn part(data: &MeshData, slot: &dyn Fn(u32) -> u16) -> MeshPart {
    let raw: Vec<RawVertex> = data
        .vertices
        .iter()
        .map(|v| RawVertex {
            pos: v.pos,
            face: v.face,
            texture: slot(v.texture),
            ao: v.ao,
            sky_light: v.sky_light,
            block_light: v.block_light,
            flags: v.flags,
            uv: v.uv,
        })
        .collect();
    to_part(&raw, &data.indices)
}

/// Renderer mesh for one chunk. `revision` must grow on every rebuild of the
/// same chunk, so the backend replaces its GPU copy.
pub fn chunk_mesh(mesh: &WorldMesh, chunk: ChunkPos, revision: u64) -> ChunkMesh {
    chunk_mesh_with(mesh, chunk, revision, &narrow_slot)
}

/// Same as [`chunk_mesh`], with the renderer's own map from logical texture id
/// to resident slot.
pub fn chunk_mesh_with(
    mesh: &WorldMesh,
    chunk: ChunkPos,
    revision: u64,
    slot: &dyn Fn(u32) -> u16,
) -> ChunkMesh {
    ChunkMesh {
        key: [i64::from(chunk.x), i64::from(chunk.y), i64::from(chunk.z)],
        revision,
        opaque: part(&mesh.opaque, slot),
        translucent: part(&mesh.translucent, slot),
        ..Default::default()
    }
}

/// Visible blocks with their name and six face texture slots, in registry
/// order. This is what a resource pack needs to build one tile per slot.
pub fn block_slots(registry: &dyn BlockRegistry) -> Vec<(String, [u32; 6])> {
    (0..registry.len() as u32)
        .filter_map(|i| registry.def(BlockId(i)))
        // 整机的主格由造型画，贴图仍给手持和掉落的小方块用。
        .filter(|d| d.visible || matches!(d.body, Some(mw_world::Body::Home(_))))
        .map(|d| (d.name.clone(), d.textures))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use mw_world::mesh::{ChunkMesher, FaceCullMesher};
    use mw_world::{BlockDef, BlockPos, Registry, World};

    fn registry() -> Registry {
        let mut r = Registry::new();
        r.register(BlockDef {
            textures: [4, 4, 5, 6, 4, 4],
            ..BlockDef::solid("base:grass", 4)
        })
        .unwrap();
        r.register(BlockDef {
            solid: false,
            opaque: false,
            liquid: true,
            translucent: true,
            ..BlockDef::solid("base:water", 7)
        })
        .unwrap();
        r.register(BlockDef {
            visible: false,
            ..BlockDef::solid("base:hidden", 8)
        })
        .unwrap();
        r
    }

    fn world(r: &Registry) -> (World, ChunkPos) {
        let mut w = World::new();
        let chunk = ChunkPos::new(0, 0, 0);
        w.insert_chunk(chunk, mw_world::Chunk::filled(mw_world::AIR));
        let grass = r.lookup("base:grass").unwrap();
        let water = r.lookup("base:water").unwrap();
        w.set_block(BlockPos::new(2, 2, 2), grass);
        w.set_block(BlockPos::new(5, 2, 5), water);
        (w, chunk)
    }

    #[test]
    fn converts_every_field_and_keeps_triangles_outward() {
        let r = registry();
        let (w, chunk) = world(&r);
        let src = FaceCullMesher.mesh(&w, &r, chunk);
        let out = chunk_mesh(&src, chunk, 9);
        assert_eq!((out.key, out.revision), ([0, 0, 0], 9));
        assert_eq!(out.opaque.vertices.len(), src.opaque.vertices.len());
        assert_eq!(out.opaque.indices, src.opaque.indices);
        assert_eq!(out.opaque.vertices.len(), 24, "one lone block");
        assert!(out.opaque.is_valid() && out.translucent.is_valid() && !out.translucent.is_empty());
        for (a, b) in src.opaque.vertices.iter().zip(&out.opaque.vertices) {
            assert_eq!(
                (
                    b.pos,
                    b.normal,
                    b.tile,
                    b.ao,
                    b.sky_light,
                    b.block_light,
                    b.flags
                ),
                (
                    a.pos,
                    a.face,
                    narrow_slot(a.texture),
                    a.ao,
                    a.sky_light,
                    a.block_light,
                    a.flags
                )
            );
        }
        for tri in out.opaque.indices.chunks(3) {
            let p = |i: u32| out.opaque.vertices[i as usize].pos;
            let (a, b, c) = (p(tri[0]), p(tri[1]), p(tri[2]));
            let (e1, e2) = (
                [b[0] - a[0], b[1] - a[1], b[2] - a[2]],
                [c[0] - a[0], c[1] - a[1], c[2] - a[2]],
            );
            let n = [
                e1[1] * e2[2] - e1[2] * e2[1],
                e1[2] * e2[0] - e1[0] * e2[2],
                e1[0] * e2[1] - e1[1] * e2[0],
            ];
            let want =
                crate::voxel::vertex::NORMALS[out.opaque.vertices[tri[0] as usize].normal as usize];
            assert!((0..3).map(|i| n[i] * want[i] as f32).sum::<f32>() > 0.);
        }
    }

    #[test]
    fn side_texture_coordinates_start_at_the_top_edge() {
        let r = registry();
        let (w, chunk) = world(&r);
        let out = chunk_mesh(&FaceCullMesher.mesh(&w, &r, chunk), chunk, 1);
        let sides = out
            .opaque
            .vertices
            .chunks(4)
            .filter(|q| !(2..4).contains(&q[0].normal));
        assert_eq!(sides.clone().count(), 4);
        for quad in sides {
            for v in quad {
                assert_eq!(v.v, if v.pos[1] == 3. { 0 } else { 1 }, "{v:?}");
                assert!(v.u <= 1);
            }
        }
    }

    #[test]
    fn slots_list_visible_blocks_only() {
        let slots = block_slots(&registry());
        let names: Vec<_> = slots.iter().map(|s| s.0.as_str()).collect();
        assert_eq!(names, ["base:grass", "base:water"]);
        assert_eq!(slots[0].1, [4, 4, 5, 6, 4, 4]);
    }
}
