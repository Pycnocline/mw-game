//! Block texture arrays: one square RGBA layer per tile id, with mip levels.
use super::layers::{pages, PAGES};
use super::surface::Surface;
use wgpu::*;

/// CPU-side layers. All layers share one square size.
pub struct TileSet {
    pub size: u32,
    pub layers: Vec<Vec<u8>>,
    /// 与 `layers` 同序的材质；比它短时，缺的按没有材质图处理。
    pub surfaces: Vec<Surface>,
}

impl TileSet {
    /// Layers are sRGB-encoded bytes, sampled without conversion.
    /// Flat-colour placeholder layers so the renderer works before art exists.
    pub fn placeholder(count: usize) -> Self {
        let size = 16;
        let layers = (0..count)
            .map(|i| {
                let h = (i as u32).wrapping_mul(2654435761);
                let base = [
                    90 + ((h >> 8) & 0x7f) as u8,
                    90 + ((h >> 16) & 0x7f) as u8,
                    90 + ((h >> 24) & 0x7f) as u8,
                ];
                (0..size * size)
                    .flat_map(|p: u32| {
                        let n = ((p.wrapping_mul(40503) >> 3) & 7) as u8;
                        [
                            base[0].saturating_add(n),
                            base[1].saturating_add(n),
                            base[2].saturating_add(n),
                            255,
                        ]
                    })
                    .collect()
            })
            .collect();
        Self {
            size,
            layers,
            surfaces: vec![],
        }
    }

    pub fn is_valid(&self) -> bool {
        self.size > 0
            && !self.layers.is_empty()
            && self
                .layers
                .iter()
                .all(|l| l.len() == (self.size * self.size * 4) as usize)
    }
}

/// Averages 2×2 blocks. Alpha is averaged too, so cut-out edges soften.
pub fn downsample(src: &[u8], size: u32) -> Vec<u8> {
    let half = (size / 2).max(1);
    let at = |x: u32, y: u32, c: usize| {
        src[((y.min(size - 1) * size + x.min(size - 1)) * 4) as usize + c] as u32
    };
    (0..half * half * 4)
        .map(|k| {
            let (c, p) = ((k % 4) as usize, k / 4);
            let (x, y) = (p % half * 2, p / half * 2);
            ((at(x, y, c) + at(x + 1, y, c) + at(x, y + 1, c) + at(x + 1, y + 1, c) + 2) / 4) as u8
        })
        .collect()
}

/// The colour pages and their sampler.
pub struct TileArray {
    pub views: [TextureView; PAGES],
    pub sampler: Sampler,
}

/// One page of `layers` square layers with all mip levels. An unused page is a single texel,
/// because the shaders bind both.
pub(super) fn page(device: &Device, label: &str, size: u32, layers: usize) -> Texture {
    let size = if layers == 0 { 1 } else { size };
    device.create_texture(&TextureDescriptor {
        label: Some(label),
        size: Extent3d {
            width: size,
            height: size,
            depth_or_array_layers: layers.max(1) as u32,
        },
        mip_level_count: size.ilog2() + 1,
        sample_count: 1,
        dimension: TextureDimension::D2,
        format: TextureFormat::Rgba8Unorm,
        usage: TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST,
        view_formats: &[],
    })
}

pub(super) fn array_view(texture: &Texture) -> TextureView {
    texture.create_view(&TextureViewDescriptor {
        dimension: Some(TextureViewDimension::D2Array),
        ..Default::default()
    })
}

impl TileArray {
    /// `per_page` is how many layers one texture array holds on this device.
    pub fn new(device: &Device, queue: &Queue, set: &TileSet, per_page: usize) -> Self {
        assert!(
            set.is_valid(),
            "tile set layers must be square RGBA of equal size"
        );
        let mips = set.size.ilog2() + 1;
        let views = pages(&set.layers, per_page).map(|layers| {
            let texture = page(device, "tiles", set.size, layers.len());
            for (layer, pixels) in layers.iter().enumerate() {
                let (mut data, mut size) = (pixels.clone(), set.size);
                for level in 0..mips {
                    queue.write_texture(
                        TexelCopyTextureInfo {
                            texture: &texture,
                            mip_level: level,
                            origin: Origin3d {
                                x: 0,
                                y: 0,
                                z: layer as u32,
                            },
                            aspect: TextureAspect::All,
                        },
                        &data,
                        TexelCopyBufferLayout {
                            offset: 0,
                            bytes_per_row: Some(size * 4),
                            rows_per_image: Some(size),
                        },
                        Extent3d {
                            width: size,
                            height: size,
                            depth_or_array_layers: 1,
                        },
                    );
                    data = downsample(&data, size);
                    size = (size / 2).max(1);
                }
            }
            array_view(&texture)
        });
        let sampler = device.create_sampler(&SamplerDescriptor {
            mag_filter: FilterMode::Nearest,
            min_filter: FilterMode::Nearest,
            mipmap_filter: MipmapFilterMode::Linear,
            address_mode_u: AddressMode::Repeat,
            address_mode_v: AddressMode::Repeat,
            ..Default::default()
        });
        Self { views, sampler }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn downsample_averages_blocks() {
        let src: Vec<u8> = [
            [0u8, 0, 0, 255],
            [100, 100, 100, 255],
            [200, 200, 200, 255],
            [100, 100, 100, 255],
        ]
        .concat();
        assert_eq!(downsample(&src, 2), vec![100, 100, 100, 255]);
    }

    #[test]
    fn placeholder_is_valid() {
        let set = TileSet::placeholder(5);
        assert!(set.is_valid() && set.layers.len() == 5);
    }
}
