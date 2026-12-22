//! 平面倒影的贴图。
use super::looking::Looking;
use crate::pipeline::DEPTH;
use crate::voxel::VoxelRenderer;
use wgpu::*;

/// 两张倒影叠成一张数组贴图。
pub(super) struct Images {
    pub color: TextureView,
    pub depth: TextureView,
    pub each: Vec<Looking>,
}

impl Images {
    pub fn new(
        v: &VoxelRenderer,
        device: &Device,
        format: TextureFormat,
        [width, height]: [u32; 2],
        count: u32,
    ) -> Self {
        let stack = |label, format| {
            device.create_texture(&TextureDescriptor {
                label: Some(label),
                size: Extent3d {
                    width,
                    height,
                    depth_or_array_layers: count,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: TextureDimension::D2,
                format,
                usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            })
        };
        let view = |t: &Texture, only: Option<u32>| {
            t.create_view(&TextureViewDescriptor {
                dimension: Some(match only {
                    Some(_) => TextureViewDimension::D2,
                    None => TextureViewDimension::D2Array,
                }),
                base_array_layer: only.unwrap_or(0),
                array_layer_count: only.map(|_| 1),
                ..Default::default()
            })
        };
        let (color, depth) = (stack("planar", format), stack("planar depth", DEPTH));
        Self {
            each: (0..count)
                .map(|k| Looking::new(v, device, view(&color, Some(k)), view(&depth, Some(k))))
                .collect(),
            color: view(&color, None),
            depth: view(&depth, None),
        }
    }

    pub fn fits(&self, format: TextureFormat, size: [u32; 2], count: u32) -> bool {
        let t = self.color.texture();
        [t.width(), t.height()] == size
            && t.format() == format
            && t.depth_or_array_layers() >= count
    }
}
