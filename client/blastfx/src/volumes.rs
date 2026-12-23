//! 场占的显存，第一次爆炸时才建。
use crate::noise;
use crate::show::{Source, Step, SOURCES};
use crate::CELLS;
use wgpu::*;

/// 画的时候每块多少格，和着色器的 `BRICK` 一致。
const BRICK: u32 = 4;
/// 代表火光的灯：八份累加、一个中心、八盏灯，和着色器的 `Lamps` 一致。
const LAMP_BYTES: u64 = 32 * 4 + 16 + 8 * 16;

/// 各步读写的体积贴图。
pub struct Volumes {
    /// 速度，w 是还在胀的速率。
    pub vel: TextureView,
    /// 火温、烟、尘、余温。
    pub mat: TextureView,
    /// 一步当中的草稿。
    pub draft: [TextureView; 3],
    pub pressure: [TextureView; 2],
    pub spread: TextureView,
    pub wall: TextureView,
    pub light: TextureView,
    pub coarse: TextureView,
}

/// 不随场重建的小东西。
pub struct Parts {
    pub step: Buffer,
    pub sources: Buffer,
    pub lamps: Buffer,
    pub noise: TextureView,
    pub clamped: Sampler,
    pub repeat: Sampler,
}

fn volume(device: &Device, label: &str, size: [u32; 3], format: TextureFormat) -> TextureView {
    let texture = device.create_texture(&TextureDescriptor {
        label: Some(label),
        size: Extent3d {
            width: size[0],
            height: size[1],
            depth_or_array_layers: size[2],
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: TextureDimension::D3,
        format,
        usage: TextureUsages::TEXTURE_BINDING
            | TextureUsages::COPY_SRC
            | TextureUsages::COPY_DST
            | if format == TextureFormat::R8Unorm {
                TextureUsages::empty()
            } else {
                TextureUsages::STORAGE_BINDING
            },
        view_formats: &[],
    });
    texture.create_view(&TextureViewDescriptor::default())
}

impl Volumes {
    /// 全零，也就是什么都没有。
    pub fn new(device: &Device) -> Self {
        let four = |label| volume(device, label, CELLS, TextureFormat::Rgba16Float);
        let one = |label| volume(device, label, CELLS, TextureFormat::R32Float);
        let small = |n: u32| CELLS.map(|v| v / n);
        Self {
            vel: four("blast velocity"),
            mat: four("blast matter"),
            draft: ["blast draft a", "blast draft b", "blast draft c"].map(four),
            pressure: ["blast pressure a", "blast pressure b"].map(one),
            spread: one("blast spread"),
            wall: one("blast wall"),
            light: volume(device, "blast light", small(2), TextureFormat::Rgba8Unorm),
            coarse: volume(
                device,
                "blast bricks",
                small(BRICK),
                TextureFormat::R32Float,
            ),
        }
    }
}

impl Parts {
    /// 建缓冲、采样器，填好噪声。
    pub fn new(device: &Device, queue: &Queue) -> Self {
        let buffer = |label, size, usage| {
            device.create_buffer(&BufferDescriptor {
                label: Some(label),
                size,
                usage: usage | BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        };
        let sampler = |mode| {
            device.create_sampler(&SamplerDescriptor {
                label: Some("blast"),
                address_mode_u: mode,
                address_mode_v: mode,
                address_mode_w: mode,
                mag_filter: FilterMode::Linear,
                min_filter: FilterMode::Linear,
                ..Default::default()
            })
        };
        let side = noise::SIDE as u32;
        let noise = volume(device, "blast noise", [side; 3], TextureFormat::R8Unorm);
        queue.write_texture(
            noise.texture().as_image_copy(),
            &crate::noise::bytes(),
            TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(side),
                rows_per_image: Some(side),
            },
            noise.texture().size(),
        );
        let bytes = |n: usize| n as u64;
        Self {
            step: buffer(
                "blast step",
                bytes(size_of::<Step>()),
                BufferUsages::UNIFORM,
            ),
            sources: buffer(
                "blast sources",
                bytes(size_of::<Source>() * SOURCES),
                BufferUsages::STORAGE,
            ),
            lamps: buffer("blast lamps", LAMP_BYTES, BufferUsages::STORAGE),
            noise,
            clamped: sampler(AddressMode::ClampToEdge),
            repeat: sampler(AddressMode::Repeat),
        }
    }
}
