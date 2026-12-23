//! 把 `mw-world` 的网格转成渲染器消费的 [`MeshPart`]。

use mw_scene::voxel::convert::{to_part, RawVertex};
use mw_scene::voxel::skirt::add_skirts;
use mw_scene::voxel::MeshPart;
use mw_world::{MeshData, Vertex};

fn raw(v: &Vertex, slot: &dyn Fn(u32) -> u16) -> RawVertex {
    // 标志位的取值与渲染器约定相同（摆动 1、液面 2、自发光 4），见测试。
    RawVertex {
        pos: v.pos,
        face: v.face,
        texture: slot(v.texture),
        ao: v.ao,
        sky_light: v.sky_light,
        block_light: v.block_light,
        flags: v.flags,
        uv: v.uv,
    }
}

/// `slot` 把世界的逻辑贴图编号换成渲染器的驻留槽位。
pub fn part(mesh: &MeshData, slot: &dyn Fn(u32) -> u16, skirt: Option<f32>) -> MeshPart {
    let mut verts: Vec<RawVertex> = mesh.vertices.iter().map(|v| raw(v, slot)).collect();
    let mut indices = mesh.indices.clone();
    if let Some(depth) = skirt {
        add_skirts(&mut verts, &mut indices, depth);
    }
    to_part(&verts, &indices)
}

#[cfg(test)]
mod tests {
    use super::*;
    use mw_scene::voxel::vertex::flags;
    use mw_world::{
        FLAG_CARD, FLAG_EMISSIVE, FLAG_FLAME, FLAG_INNER_LEAF, FLAG_LIQUID_SURFACE, FLAG_WAVING,
    };

    #[test]
    fn flag_values_agree_with_renderer() {
        assert_eq!(FLAG_WAVING, flags::SWAY);
        assert_eq!(FLAG_LIQUID_SURFACE, flags::LIQUID);
        assert_eq!(FLAG_EMISSIVE, flags::EMISSIVE);
        assert_eq!(FLAG_CARD, flags::CARD);
        assert_eq!(FLAG_FLAME, flags::FLAME);
        assert_eq!(FLAG_INNER_LEAF, flags::INNER_LEAF);
    }

    #[test]
    fn empty_mesh_is_empty_and_valid() {
        let p = part(&MeshData::default(), &|t| t as u16, None);
        assert!(p.is_empty() && p.is_valid());
    }
}
