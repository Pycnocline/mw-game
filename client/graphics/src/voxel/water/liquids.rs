//! 认出哪些贴图层是液体。
use crate::voxel::chunk_table::Sheets;
use crate::voxel::layers::LayerTable;
use mw_scene::voxel::vertex::{flags, ChunkVertex};
use mw_scene::voxel::MeshPart;

/// 见过的液体各用哪一层贴图。水的侧面没有标志，靠贴图认出来。
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::voxel) struct Liquids(pub [u32; 4]);

impl Default for Liquids {
    fn default() -> Self {
        Self([u32::MAX; 4])
    }
}

impl Liquids {
    /// 是不是水的顶点。与着色器里的 `wetness` 用同一套办法认。
    pub fn is_wet(&self, v: &ChunkVertex, layers: &LayerTable) -> bool {
        let liquid =
            || v.flags & flags::LIQUID != 0 || self.0.contains(&u32::from(layers.layer(v.tile)));
        v.flags & flags::EMISSIVE == 0 && liquid()
    }

    /// 这块网格里有没有水、有没有别的半透明方块。
    pub fn sort(&self, part: &MeshPart, layers: &LayerTable) -> Sheets {
        part.vertices.iter().fold(Sheets::default(), |seen, v| {
            let wet = self.is_wet(v, layers);
            seen.or(Sheets { clear: !wet, wet })
        })
    }

    /// 预先记下液体用的贴图。整片封冻的水没有露天的液面，靠网格里的标志认不出来。
    pub fn know(&mut self, tiles: &[u16], layers: &LayerTable) {
        for &tile in tiles {
            self.add(u32::from(layers.layer(tile)));
        }
    }

    fn add(&mut self, layer: u32) {
        if !self.0.contains(&layer) {
            if let Some(free) = self.0.iter_mut().find(|l| **l == u32::MAX) {
                *free = layer;
            }
        }
    }

    /// 记下这块网格里液面用的贴图。超过四种的不记，它们的侧面照玻璃画。
    pub fn learn(&mut self, part: &MeshPart, layers: &LayerTable) {
        let tops = part
            .vertices
            .iter()
            .filter(|v| v.flags & flags::LIQUID != 0 && v.flags & flags::EMISSIVE == 0);
        for v in tops {
            self.add(u32::from(layers.layer(v.tile)));
        }
    }
}
