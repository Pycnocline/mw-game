//! 只为实验模式分配历史。单个缓冲和私有图像总量都在申请前核对。
use crate::voxel::surface_array::guarded;
use wgpu::*;

pub(super) struct Images {
    pub frames: TextureView,
    pub levels: Buffer,
    pub features: TextureView,
    pub fixed: Buffer,
    pub past: Buffer,
}

fn image(device: &Device, [width, height]: [u32; 2], layers: u32, label: &str) -> TextureView {
    device
        .create_texture(&TextureDescriptor {
            label: Some(label),
            size: Extent3d {
                width,
                height,
                depth_or_array_layers: layers,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: TextureDimension::D2,
            format: TextureFormat::Rgba32Uint,
            usage: TextureUsages::TEXTURE_BINDING | TextureUsages::STORAGE_BINDING,
            view_formats: &[],
        })
        .create_view(&TextureViewDescriptor::default())
}

/// 按逻辑尺寸计。驱动的页对齐、管线与本来就要用的输入输出另外占用。
fn footprint(render: [u32; 2], display: [u32; 2]) -> u64 {
    let area = |[x, y]: [u32; 2]| u64::from(x) * u64::from(y);
    area(render) * 12 * 16 + area(display) * (3 * 16 + 32 + 12) + 48
}

impl Images {
    pub fn new(device: &Device, render: [u32; 2], display: [u32; 2]) -> Result<Self, String> {
        if display.contains(&0) || render != display.map(|x| x.div_ceil(2)) {
            return Err("实验超分仅支持每边一半的绘制尺寸".into());
        }
        let limits = device.limits();
        let pixels = u64::from(display[0]) * u64::from(display[1]);
        let largest = limits
            .max_storage_buffer_binding_size
            .min(limits.max_buffer_size);
        if pixels * 32 > largest || footprint(render, display) > 640 << 20 {
            return Err("实验超分所需历史超过缓冲或显存预算".into());
        }
        let buffer = |size, label| {
            device.create_buffer(&BufferDescriptor {
                label: Some(label),
                size,
                usage: BufferUsages::STORAGE,
                mapped_at_creation: false,
            })
        };
        guarded(device, || Self {
            frames: image(device, render, 12, "upscale ai frames"),
            levels: buffer(48, "upscale ai exposure"),
            features: image(device, display, 3, "upscale ai features"),
            fixed: buffer(pixels * 32, "upscale ai fixed"),
            past: buffer(pixels * 12, "upscale ai last"),
        })
    }
}

#[test]
fn odd_display_uses_rounded_input() {
    assert_eq!(
        footprint([1280, 685], [2560, 1369]),
        1280 * 685 * 192 + 2560 * 1369 * 92 + 48
    );
    assert!(footprint([1920, 1080], [3840, 2160]) > 640 << 20);
}
