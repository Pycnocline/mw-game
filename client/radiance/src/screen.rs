//! 缩小的间接受光贴图，两张轮换：一张写本帧，一张是上一帧。
use wgpu::*;

pub struct Screen {
    size: [u32; 2],
    views: [TextureView; 2],
    at: usize,
}

impl Screen {
    pub fn new(device: &Device, full: [u32; 2], shrink: u32) -> Self {
        let size = full.map(|v| v.div_ceil(shrink));
        let make = || {
            device
                .create_texture(&TextureDescriptor {
                    label: Some("radiance light"),
                    size: Extent3d {
                        width: size[0],
                        height: size[1],
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: TextureDimension::D2,
                    format: TextureFormat::Rgba16Float,
                    usage: TextureUsages::STORAGE_BINDING
                        | TextureUsages::TEXTURE_BINDING
                        | TextureUsages::COPY_SRC,
                    view_formats: &[],
                })
                .create_view(&TextureViewDescriptor::default())
        };
        Self {
            size,
            views: [make(), make()],
            at: 0,
        }
    }

    pub fn fits(&self, full: [u32; 2], shrink: u32) -> bool {
        self.size == full.map(|v| v.div_ceil(shrink))
    }

    pub fn size(&self) -> [u32; 2] {
        self.size
    }

    /// 换一张来写。
    pub fn flip(&mut self) {
        self.at ^= 1;
    }

    /// 本帧写入的一张。
    pub fn current(&self) -> &TextureView {
        &self.views[self.at]
    }

    /// 上一帧的一张。
    pub fn previous(&self) -> &TextureView {
        &self.views[self.at ^ 1]
    }
}
