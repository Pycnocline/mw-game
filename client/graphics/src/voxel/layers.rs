//! 贴图槽位到纹理数组层的映射：图像和材质都相同的槽位共用一层。
//!
//! 网格里带的是槽位号，上传顶点时按表换成层号。一个纹理数组装不下时接着放第二页，层号从
//! [`PAGE`] 起算，着色器按层号选页。两页都满时，多出来的图像
//! 画成缺失贴图（第 0 层），让玩家仍能进世界。

use super::surface::Surface;
use super::textures::TileSet;
use mw_scene::voxel::vertex::{ChunkVertex, VERTEX_BYTES};
use std::collections::HashMap;

/// 第二页的第一个层号，也是一页最多的层数，与着色器里的 `PAGE` 相同。
pub const PAGE: usize = 2048;
/// 每种贴图有几页。
pub const PAGES: usize = 2;

/// 按页切开；`per_page` 是显卡一个纹理数组能装的层数。
pub(super) fn pages<T>(layers: &[T], per_page: usize) -> [&[T]; PAGES] {
    let (first, second) = layers.split_at(per_page.min(layers.len()));
    [first, second]
}

/// 一套贴图去重后的结果。
pub struct Layers {
    /// 只含互不相同的图像，第 0 层仍是缺失贴图。
    pub set: TileSet,
    /// 下标是槽位号，值是层号。
    pub table: LayerTable,
    /// 因层数不够而画成缺失贴图的不同图像数。
    pub dropped: usize,
}

/// 槽位号到层号的表。
#[derive(Clone, Debug, Default)]
pub struct LayerTable(Vec<u16>);

impl LayerTable {
    /// 槽位对应的层；表外的槽位显示缺失贴图。
    pub fn layer(&self, slot: u16) -> u16 {
        self.0.get(usize::from(slot)).copied().unwrap_or(0)
    }

    /// 第 `per_page` 层起挪到第二页的层号上。
    pub fn paged(mut self, per_page: usize) -> Self {
        for layer in &mut self.0 {
            if usize::from(*layer) >= per_page {
                *layer = (usize::from(*layer) - per_page + PAGE) as u16;
            }
        }
        self
    }

    /// 按上传字节布局打包顶点，贴图字段换成层号。
    pub fn pack<'a>(&self, vertices: impl ExactSizeIterator<Item = &'a ChunkVertex>) -> Vec<u8> {
        let mut out = Vec::with_capacity(vertices.len() * VERTEX_BYTES);
        for v in vertices {
            let mut v = *v;
            v.tile = self.layer(v.tile);
            out.extend_from_slice(&v.to_bytes());
        }
        out
    }
}

/// 合并颜色和材质都相同的层，保持首次出现的顺序，最多保留 `limit` 层。
pub fn dedupe(set: &TileSet, limit: usize) -> Layers {
    let mut seen: HashMap<(&[u8], &Surface), Option<u16>> = HashMap::new();
    let (mut layers, mut surfaces) = (Vec::new(), Vec::new());
    let mut dropped = 0;
    let limit = limit.min(usize::from(u16::MAX));
    let plain = Surface::default();
    let table = set
        .layers
        .iter()
        .enumerate()
        .map(|(slot, pixels)| {
            let surface = set.surfaces.get(slot).unwrap_or(&plain);
            let layer = *seen.entry((pixels, surface)).or_insert_with(|| {
                if layers.len() < limit {
                    layers.push(pixels.clone());
                    surfaces.push(surface.clone());
                    Some((layers.len() - 1) as u16)
                } else {
                    dropped += 1;
                    None
                }
            });
            layer.unwrap_or(0)
        })
        .collect();
    Layers {
        set: TileSet {
            size: set.size,
            layers,
            surfaces,
        },
        table: LayerTable(table),
        dropped,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn set(values: &[u8]) -> TileSet {
        TileSet {
            size: 1,
            layers: values.iter().map(|&v| vec![v; 4]).collect(),
            surfaces: vec![],
        }
    }

    #[test]
    fn identical_images_share_a_layer() {
        let got = dedupe(&set(&[0, 7, 9, 7, 0]), 2048);
        assert_eq!(got.set.layers, set(&[0, 7, 9]).layers);
        let layers: Vec<u16> = (0..6).map(|s| got.table.layer(s)).collect();
        assert_eq!(layers, [0, 1, 2, 1, 0, 0]);
        assert_eq!(got.dropped, 0);
    }

    #[test]
    fn overflowing_images_fall_back_to_the_missing_layer() {
        let got = dedupe(&set(&[0, 1, 2, 3, 1, 3]), 3);
        assert_eq!(got.set.layers.len(), 3);
        let layers: Vec<u16> = (0..6).map(|s| got.table.layer(s)).collect();
        assert_eq!(layers, [0, 1, 2, 0, 1, 0]);
        assert_eq!(got.dropped, 1);
    }

    #[test]
    fn the_same_colours_with_another_surface_get_their_own_layer() {
        let mut two = set(&[5, 5, 5]);
        let shiny = Surface {
            map: vec![255; 4],
            ..Surface::default()
        };
        two.surfaces = vec![Surface::default(), shiny.clone()];
        let got = dedupe(&two, 2048);
        let layers: Vec<u16> = (0..3).map(|s| got.table.layer(s)).collect();
        assert_eq!(layers, [0, 1, 0]);
        assert_eq!(got.set.surfaces, [Surface::default(), shiny]);
    }
}
