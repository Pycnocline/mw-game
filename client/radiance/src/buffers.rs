//! 探针哈希表、方向格和受光缓冲。容量固定，和 `common.wgsl` 里的常量一致。
use crate::Detail;
use mw_graphics::effect::{FrameInputs, GeometryInputs};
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
    eye_proj: [f32; 16],
    inv_eye_proj: [f32; 16],
    eye: [f32; 4],
    sun: [f32; 4],
    size: [u32; 2],
    frame: u32,
    stride: u32,
    prev_eye_proj: [f32; 16],
    prev_eye: [f32; 4],
    sun_color: [f32; 4],
    /// 天光球谐系数。
    sky: [[f32; 4]; 9],
    /// 受光贴图缩小几倍，一条射线最多走几步，后两个不用。
    limits: [u32; 4],
}

/// 每帧最多发这么多条射线：单个方向格的计数只有 16 位。
pub const MOST_RAYS: u32 = 65535;

/// 一条射线管的像素块边长。
pub fn stride(size: [u32; 2], budget: u32) -> u32 {
    let rays = |s: u32| size[0].div_ceil(s) * size[1].div_ceil(s);
    (2..64).find(|&s| rays(s) <= budget).unwrap_or(64)
}

/// 一帧的相机，留给下一帧找回历史值。
#[derive(Clone, Copy)]
pub struct Camera {
    eye_proj: [f32; 16],
    eye: [f32; 4],
    /// `eye` 减过的渲染原点，x、z，格。
    origin: [i64; 2],
}

impl Camera {
    pub fn of(scene: &FrameInputs) -> Self {
        Self {
            eye_proj: scene.eye_proj.to_cols_array(),
            eye: scene.eye.extend(0.).to_array(),
            origin: scene.origin,
        }
    }

    /// 换成减去 `origin` 的坐标，渲染原点挪动的那一帧才对得上。
    /// 探针的键按 1024 格循环，能整除原点的步长，不用跟着换。
    pub fn seen_from(mut self, origin: [i64; 2]) -> Self {
        for (axis, at) in [(0, 0), (2, 1)] {
            self.eye[axis] += self.origin[at].wrapping_sub(origin[at]) as f32;
        }
        self.origin = origin;
        self
    }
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
    /// 各探针在上一级的八个邻居。
    pub near: Buffer,
    /// 按探针数写出的派发大小。
    pub args: Buffer,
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
            near: store("radiance near", PROBES * 8 * 4),
            args: make(
                "radiance args",
                6 * 12,
                BufferUsages::STORAGE | BufferUsages::INDIRECT,
            ),
        }
    }

    /// 写全局量并清掉每帧重建的缓冲。
    pub fn begin(
        &self,
        queue: &Queue,
        encoder: &mut CommandEncoder,
        geometry: &GeometryInputs<'_>,
        (frame, previous): (u32, Camera),
        detail: Detail,
    ) {
        let (scene, day) = (&geometry.frame, geometry.daylight);
        // 命中点大多在画面外，查不到云影图，阳光按平均云量算。
        let sun = day.main_on_average();
        let uniforms = Uniforms {
            eye_proj: scene.eye_proj.to_cols_array(),
            inv_eye_proj: scene.eye_proj.inverse().to_cols_array(),
            eye: scene.eye.extend(0.).to_array(),
            sun: day.main.dir.extend(sun.max_element()).to_array(),
            size: scene.size,
            frame,
            stride: stride(scene.size, detail.rays),
            prev_eye_proj: previous.eye_proj,
            prev_eye: previous.eye,
            sun_color: sun.extend(0.).to_array(),
            sky: day.sky.map(|c| c.extend(0.).to_array()),
            limits: [detail.shrink, detail.steps, 0, 0],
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_moved_origin_keeps_the_last_camera_in_place() {
        let last = Camera {
            eye_proj: [0.; 16],
            eye: [6200., 70., -10., 0.],
            origin: [0, 4096],
        };
        assert_eq!(last.seen_from([0, 4096]).eye, last.eye);
        assert_eq!(last.seen_from([4096, 0]).eye, [2104., 70., 4086., 0.]);
    }

    #[test]
    fn rays_stay_within_budget_at_any_size() {
        for size in [[640, 360], [1715, 965], [1920, 1080], [3840, 2160]] {
            let s = stride(size, MOST_RAYS);
            assert!(size[0].div_ceil(s) * size[1].div_ceil(s) <= MOST_RAYS);
        }
        assert_eq!(stride([640, 360], MOST_RAYS), 2);
        assert_eq!(stride([3840, 2160], MOST_RAYS), 12);
    }
}
