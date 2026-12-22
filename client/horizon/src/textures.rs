//! 把远景数据放进显卡贴图。
use crate::field::{halve, Field, LEVELS, SIZE};
use wgpu::*;

pub struct Textures {
    heights: Texture,
    colors: Texture,
    beds: Texture,
    waters: Texture,
    pub height_view: TextureView,
    pub color_view: TextureView,
    pub bed_view: TextureView,
    pub water_view: TextureView,
    /// 当前数据的原点和最高处；还没有数据时是 `None`。
    pub loaded: Option<([i32; 2], f32)>,
    /// 当前数据里的水面有多大。
    pub wet: f32,
}

fn texture(device: &Device, format: TextureFormat, levels: u32) -> Texture {
    device.create_texture(&TextureDescriptor {
        label: Some("horizon field"),
        size: Extent3d {
            width: SIZE as u32,
            height: SIZE as u32,
            depth_or_array_layers: 1,
        },
        mip_level_count: levels,
        sample_count: 1,
        dimension: TextureDimension::D2,
        format,
        usage: TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST,
        view_formats: &[],
    })
}

fn write(queue: &Queue, texture: &Texture, level: u32, side: usize, bytes: &[u8]) {
    queue.write_texture(
        TexelCopyTextureInfo {
            texture,
            mip_level: level,
            origin: Origin3d::ZERO,
            aspect: TextureAspect::All,
        },
        bytes,
        TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(side as u32 * 4),
            rows_per_image: None,
        },
        Extent3d {
            width: side as u32,
            height: side as u32,
            depth_or_array_layers: 1,
        },
    );
}

impl Textures {
    pub fn new(device: &Device) -> Self {
        let heights = texture(device, TextureFormat::R32Float, LEVELS);
        let colors = texture(device, TextureFormat::Rgba8Unorm, 1);
        let beds = texture(device, TextureFormat::Rgba8Unorm, 1);
        let waters = texture(device, TextureFormat::Rgba8Unorm, 1);
        let view = |t: &Texture| t.create_view(&TextureViewDescriptor::default());
        Self {
            height_view: view(&heights),
            color_view: view(&colors),
            bed_view: view(&beds),
            water_view: view(&waters),
            beds,
            waters,
            heights,
            colors,
            loaded: None,
            wet: 0.,
        }
    }

    pub fn set(&mut self, queue: &Queue, field: &Field) {
        for (to, from) in [
            (&self.colors, &field.colors),
            (&self.beds, &field.beds),
            (&self.waters, &field.waters),
        ] {
            write(queue, to, 0, SIZE, bytemuck::cast_slice(from));
        }
        let mut level = field.heights.clone();
        let mut side = SIZE;
        for mip in 0..LEVELS {
            write(
                queue,
                &self.heights,
                mip,
                side,
                bytemuck::cast_slice(&level),
            );
            if side > 1 {
                level = halve(&level, side);
                side /= 2;
            }
        }
        let top = field.heights.iter().copied().fold(f32::MIN, f32::max);
        self.loaded = Some((field.origin, top));
        self.wet = field.wet;
    }
}
