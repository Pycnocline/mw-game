//! 把 `mw-world` 的网格转成渲染器消费的 [`MeshPart`]。

use mw_scene::voxel::convert::{to_part, RawVertex};
use mw_scene::voxel::MeshPart;
use mw_world::{MeshData, Vertex};

fn raw(v: &Vertex) -> RawVertex {
    // 标志位的取值与渲染器约定相同（摆动 1、液面 2、自发光 4），见测试。
    RawVertex {
        pos: v.pos,
        face: v.face,
        texture: mw_scene::voxel::world_mesh::narrow_slot(v.texture),
        ao: v.ao,
        sky_light: v.sky_light,
        block_light: v.block_light,
        flags: v.flags,
    }
}

pub fn part(mesh: &MeshData) -> MeshPart {
    let verts: Vec<RawVertex> = mesh.vertices.iter().map(raw).collect();
    to_part(&verts, &mesh.indices)
}

#[cfg(test)]
mod tests {
    use super::*;
    use mw_scene::voxel::vertex::flags;
    use mw_world::{FLAG_EMISSIVE, FLAG_LIQUID_SURFACE, FLAG_WAVING};

    #[test]
    fn flag_values_agree_with_renderer() {
        assert_eq!(FLAG_WAVING, flags::SWAY);
        assert_eq!(FLAG_LIQUID_SURFACE, flags::LIQUID);
        assert_eq!(FLAG_EMISSIVE, flags::EMISSIVE);
    }

    #[test]
    fn empty_mesh_is_empty_and_valid() {
        let p = part(&MeshData::default());
        assert!(p.is_empty() && p.is_valid());
    }
}
