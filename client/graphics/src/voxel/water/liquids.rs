//! 认出哪些贴图层是液体。
use crate::voxel::layers::LayerTable;
use mw_scene::voxel::vertex::flags;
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
    /// 记下这块网格里液面用的贴图。超过四种的不记，它们的侧面照玻璃画。
    pub fn learn(&mut self, part: &MeshPart, layers: &LayerTable) {
        let tops = part
            .vertices
            .iter()
            .filter(|v| v.flags & flags::LIQUID != 0 && v.flags & flags::EMISSIVE == 0);
        for v in tops {
            let layer = u32::from(layers.layer(v.tile));
            if !self.0.contains(&layer) {
                if let Some(free) = self.0.iter_mut().find(|l| **l == u32::MAX) {
                    *free = layer;
                }
            }
        }
    }
}
