//! 按画面尺寸分配的缓冲和贴图。特征按 [像素][4 通道一组] 存半精度，一组 8 字节。

use crate::layout::Widths;
use wgpu::*;

/// 各缓冲在 [`Buffers::features`] 里的位置。
#[derive(Clone, Copy)]
pub enum Slot {
    Input,
    A,
    X1,
    P1,
    T2,
    X2,
    P2,
    T3,
    X3,
    Y2,
    Y1,
}

pub struct Buffers {
    pub render: [u32; 2],
    pub display: [u32; 2],
    /// 三层的画面尺寸。
    pub levels: [[u32; 2]; 3],
    features: Vec<Buffer>,
    /// 扩张运动和视线距离，当前帧与上一帧轮换。
    pub fields: [Buffer; 2],
    /// 网络自己的历史（映射后的颜色），同样轮换。
    pub history: [Texture; 2],
    /// 通用超分的结果。
    pub general: Texture,
}

impl Buffers {
    pub fn new(
        device: &Device,
        widths: Widths,
        render: [u32; 2],
        display: [u32; 2],
    ) -> Result<Self, String> {
        let half = |s: [u32; 2]| s.map(|v| v / 2);
        let levels = [render, half(render), half(half(render))];
        let [a, b, c] = widths.0.map(|n| n as u64 / 4);
        let layout = [
            (0, 9),
            (0, a),
            (0, a),
            (1, a),
            (1, b),
            (1, b),
            (2, b),
            (2, c),
            (2, c),
            (1, b),
            (0, a),
        ];
        let pixels = |level: usize| u64::from(levels[level][0]) * u64::from(levels[level][1]);
        let largest = (pixels(0) * 16)
            .max(pixels(0) * 9 * 8)
            .max(pixels(0) * a * 8);
        let limits = device.limits();
        let cap = limits
            .max_storage_buffer_binding_size
            .min(limits.max_buffer_size);
        if levels[2].contains(&0) || largest > cap {
            return Err(format!(
                "这个画面尺寸放不进显卡缓冲（要 {} MB，上限 {} MB）",
                largest >> 20,
                cap >> 20
            ));
        }
        if render
            .iter()
            .any(|v| v * 2 > limits.max_texture_dimension_2d)
        {
            return Err("画面尺寸超出显卡贴图上限".into());
        }
        let buffer = |size| {
            device.create_buffer(&BufferDescriptor {
                label: Some("correction net"),
                size,
                usage: BufferUsages::STORAGE,
                mapped_at_creation: false,
            })
        };
        let image = || {
            device.create_texture(&TextureDescriptor {
                label: Some("correction net"),
                size: Extent3d {
                    width: render[0] * 2,
                    height: render[1] * 2,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: TextureDimension::D2,
                format: TextureFormat::Rgba16Float,
                usage: TextureUsages::STORAGE_BINDING
                    | TextureUsages::TEXTURE_BINDING
                    | TextureUsages::COPY_DST,
                view_formats: &[],
            })
        };
        Ok(Self {
            render,
            display,
            levels,
            features: layout
                .iter()
                .map(|&(level, groups)| buffer(pixels(level) * groups * 8))
                .collect(),
            fields: [buffer(pixels(0) * 16), buffer(pixels(0) * 16)],
            history: [image(), image()],
            general: image(),
        })
    }

    pub fn features(&self, slot: Slot) -> &Buffer {
        &self.features[slot as usize]
    }
}
