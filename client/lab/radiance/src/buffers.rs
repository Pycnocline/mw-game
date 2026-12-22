//! 探针哈希表、方向格和受光缓冲。容量固定，和 `common.wgsl` 里的常量一致。
use mw_graphics::effect::SceneInputs;
use wgpu::*;

/// 每级哈希表的项数。
const TABLE: u64 = 32768;
const LEVELS: u64 = 3;
/// 每级的方向格总数。
pub const BINS: u32 = 524_288;
/// 第 0 级的探针上限。
pub const PROBES_0: u32 = 16384;
/// 三级探针上限之和。
const PROBES: u64 = 16384 + 4096 + 1024;

/// 全局量，布局与 `common.wgsl` 的 `Frame` 一致。
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Uniforms {
    view_proj: [f32; 16],
    inv_view_proj: [f32; 16],
    eye: [f32; 4],
    sun: [f32; 4],
    size: [u32; 2],
    frame: u32,
    pad: u32,
}

pub struct Buffers {
    pub uniforms: Buffer,
    pub keys: Buffer,
    pub values: Buffer,
    pub counters: Buffer,
    pub probes: Buffer,
    pub bins: Buffer,
    pub merged: Buffer,
    pub lit: Buffer,
    /// 上一帧第 0 级的键和值。
    pub previous: Buffer,
    /// 上一帧的受光。
    pub was: Buffer,
}

impl Buffers {
    pub fn new(device: &Device) -> Self {
        let make = |label, size, usage| {
            device.create_buffer(&BufferDescriptor {
                label: Some(label),
                size,
                usage,
                mapped_at_creation: false,
            })
        };
        let storage = BufferUsages::STORAGE | BufferUsages::COPY_DST | BufferUsages::COPY_SRC;
        let store = |label, size| make(label, size, storage);
        let bins = LEVELS * u64::from(BINS) * 16;
        let lit = u64::from(PROBES_0) * 6 * 16;
        Self {
            uniforms: make(
                "radiance frame",
                std::mem::size_of::<Uniforms>() as u64,
                BufferUsages::UNIFORM | BufferUsages::COPY_DST,
            ),
            keys: store("radiance keys", LEVELS * TABLE * 4),
            values: store("radiance values", LEVELS * TABLE * 4),
            counters: store("radiance counters", 16),
            probes: store("radiance probes", PROBES * 16),
            bins: store("radiance bins", bins),
            merged: store("radiance merged", bins),
            lit: store("radiance lit", lit),
            previous: store("radiance previous", 2 * TABLE * 4),
            was: store("radiance was", lit),
        }
    }

    /// 写全局量并清掉每帧重建的缓冲。
    pub fn begin(
        &self,
        queue: &Queue,
        encoder: &mut CommandEncoder,
        scene: &SceneInputs<'_>,
        frame: u32,
    ) {
        let uniforms = Uniforms {
            view_proj: scene.view_proj.to_cols_array(),
            inv_view_proj: scene.view_proj.inverse().to_cols_array(),
            eye: scene.eye.extend(0.).to_array(),
            sun: scene.sun.extend(scene.daylight).to_array(),
            size: scene.size,
            frame,
            pad: 0,
        };
        queue.write_buffer(&self.uniforms, 0, bytemuck::bytes_of(&uniforms));
        for buffer in [&self.keys, &self.counters, &self.probes, &self.bins] {
            encoder.clear_buffer(buffer, 0, None);
        }
    }

    /// 把本帧第 0 级留给下一帧做混合和再次反弹。
    pub fn keep(&self, encoder: &mut CommandEncoder) {
        let half = TABLE * 4;
        encoder.copy_buffer_to_buffer(&self.keys, 0, &self.previous, 0, half);
        encoder.copy_buffer_to_buffer(&self.values, 0, &self.previous, half, half);
        encoder.copy_buffer_to_buffer(&self.lit, 0, &self.was, 0, self.was.size());
    }
}
