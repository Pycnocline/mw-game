//! GPU-independent mining crack overlay geometry for full and sub-block shapes.
//! Generates outward-facing textured quads with 1:1 sub-block UV cropping and
//! deterministic per-`(cell, face)` UV orientation so cracks never flicker.

use super::outline::{LocalBox, FULL};
use glam::{Mat4, Quat};
use mw_player::crack_stage;

/// 三维方块格坐标。
pub type Cell = [i32; 3];

/// 裂纹贴图阶段总数（`0..=9`）。
pub const CRACK_STAGES: usize = 10;

/// 裂纹面片沿外法线抬高的距离，避免与方块表面深度竞争。
pub const SURFACE_OFFSET: f32 = 0.0015;

/// 裂纹叠加网格的单个顶点，不依赖任何图形接口。
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CrackVertex {
    /// 世界空间位置（调用变换前为格坐标所在空间）。
    pub pos: [f64; 3],
    /// 裁剪并定向后的贴图坐标（`0..=1`）。
    pub uv: [f32; 2],
    /// 该面对应的光照：`[block_light, sky_light]`，范围 `0..=1`。
    pub light: [f32; 2],
}

/// 单个正在挖掘的方块的裂纹叠加层。
#[derive(Clone, Debug, PartialEq)]
pub struct CrackOverlay {
    /// 裂纹阶段编号 `0..=9`。
    pub stage: u8,
    /// 四边形顶点列表，每个面 4 个顶点，逆时针朝外。
    pub vertices: Vec<CrackVertex>,
    /// 三角形索引，每个面 2 个三角形（6 个索引）。
    pub indices: Vec<u32>,
}

impl CrackOverlay {
    /// 使用自定义映射把所有顶点位置变换到世界空间，适配旋转或弯曲的附着空间。
    pub fn transform_with(&mut self, mut map: impl FnMut([f64; 3]) -> [f64; 3]) {
        for v in &mut self.vertices {
            v.pos = map(v.pos);
        }
    }

    /// 用 4x4 矩阵变换所有顶点位置。
    pub fn transform_mat4(&mut self, matrix: Mat4) {
        let matrix = matrix.as_dmat4();
        self.transform_with(|p| {
            matrix
                .transform_point3(glam::DVec3::from_array(p))
                .to_array()
        });
    }

    /// 用平移偏移和旋转四元数变换所有顶点位置（先旋转再平移）。
    pub fn transform_rt(&mut self, rotation: Quat, offset: [f64; 3]) {
        let rotation = rotation.as_dquat();
        let shift = glam::DVec3::from_array(offset);
        self.transform_with(|p| (rotation * glam::DVec3::from_array(p) + shift).to_array());
    }
}

/// 6 个轴向面框 `(normal, right, up)`，与 `voxel::drops::FACES` 一致，`right × up = normal`。
const FACES: [([i32; 3], [i32; 3], [i32; 3]); 6] = [
    ([1, 0, 0], [0, 0, -1], [0, 1, 0]),
    ([-1, 0, 0], [0, 0, 1], [0, 1, 0]),
    ([0, 1, 0], [1, 0, 0], [0, 0, -1]),
    ([0, -1, 0], [1, 0, 0], [0, 0, 1]),
    ([0, 0, 1], [1, 0, 0], [0, 1, 0]),
    ([0, 0, -1], [-1, 0, 0], [0, 1, 0]),
];

const MIN_SPAN: f32 = 1e-4;

fn face_variant(cell: Cell, face: usize) -> u32 {
    let mut h = (cell[0] as u32).wrapping_mul(0x9e37_79b1)
        ^ (cell[1] as u32).wrapping_mul(0x85eb_ca77)
        ^ (cell[2] as u32).wrapping_mul(0xc2b2_ae3d)
        ^ (face as u32).wrapping_mul(0x27d4_eb2f);
    h = (h ^ (h >> 15)).wrapping_mul(0x2c1b_3c6d);
    h ^= h >> 12;
    h & 7
}

fn orient_uv([u, v]: [f32; 2], variant: u32) -> [f32; 2] {
    let u = if (variant & 4) != 0 { 1.0 - u } else { u };
    match variant & 3 {
        0 => [u, v],
        1 => [1.0 - v, u],
        2 => [1.0 - u, 1.0 - v],
        _ => [v, 1.0 - u],
    }
}

/// 把盒子 `(lo, hi)` 在带符号轴向量 `axis` 上的区间映射到 `0..=1` 的贴图区间。
fn axis_bounds(lo: [f32; 3], hi: [f32; 3], axis: [i32; 3]) -> (f32, f32) {
    for i in 0..3 {
        if axis[i] > 0 {
            return (lo[i], hi[i]);
        }
        if axis[i] < 0 {
            return (1.0 - hi[i], 1.0 - lo[i]);
        }
    }
    (0.0, 1.0)
}

fn axis_coord(lo: [f32; 3], hi: [f32; 3], axis: [i32; 3]) -> f32 {
    for i in 0..3 {
        if axis[i] > 0 {
            return hi[i];
        }
        if axis[i] < 0 {
            return lo[i];
        }
    }
    0.0
}

/// 为格 `cell` 生成带统一光照与可选矩阵变换的裂纹叠加层。`fraction <= 0.0` 返回 `None`。
/// `boxes` 为空时按整格处理。
pub fn crack_overlay(
    cell: Cell,
    fraction: f32,
    boxes: &[LocalBox],
    transform: Option<Mat4>,
    light: [f32; 2],
) -> Option<CrackOverlay> {
    let mut overlay = crack_overlay_lit(cell, fraction, boxes, |_| light)?;
    if let Some(matrix) = transform {
        overlay.transform_mat4(matrix);
    }
    Some(overlay)
}

/// 为格 `cell` 生成按面采样光照的裂纹叠加层。`light_for_face` 接收该面的外法线整向量。
/// `fraction <= 0.0`（或 NaN）返回 `None`。`boxes` 为空时按整格处理。
pub fn crack_overlay_lit(
    cell: Cell,
    fraction: f32,
    boxes: &[LocalBox],
    mut light_for_face: impl FnMut([i32; 3]) -> [f32; 2],
) -> Option<CrackOverlay> {
    if fraction.is_nan() || fraction <= 0.0 {
        return None;
    }
    let stage = crack_stage(fraction).min((CRACK_STAGES - 1) as u8);
    let shapes = if boxes.is_empty() {
        std::slice::from_ref(&FULL)
    } else {
        boxes
    };
    let origin = cell.map(f64::from);
    let mut vertices = Vec::with_capacity(shapes.len() * 24);
    let mut indices = Vec::with_capacity(shapes.len() * 36);
    let face_lights: [[f32; 2]; 6] = std::array::from_fn(|f| {
        let l = light_for_face(FACES[f].0);
        [l[0].clamp(0.0, 1.0), l[1].clamp(0.0, 1.0)]
    });
    for &(lo, hi) in shapes {
        for (face, &(n, r, u)) in FACES.iter().enumerate() {
            let (s0, s1) = axis_bounds(lo, hi, r);
            let (t0, t1) = axis_bounds(lo, hi, u);
            if s1 - s0 <= MIN_SPAN || t1 - t0 <= MIN_SPAN {
                continue;
            }
            let d = axis_coord(lo, hi, n);
            let variant = face_variant(cell, face);
            let base = vertices.len() as u32;
            let corners = [
                (s0, t0, [s0, 1.0 - t0]),
                (s1, t0, [s1, 1.0 - t0]),
                (s1, t1, [s1, 1.0 - t1]),
                (s0, t1, [s0, 1.0 - t1]),
            ];
            for (sc, tc, raw_uv) in corners {
                let pos = std::array::from_fn(|i| {
                    let on_n = if n[i] != 0 { d } else { 0.0 };
                    let on_r = if r[i] > 0 {
                        sc
                    } else if r[i] < 0 {
                        1.0 - sc
                    } else {
                        0.0
                    };
                    let on_u = if u[i] > 0 {
                        tc
                    } else if u[i] < 0 {
                        1.0 - tc
                    } else {
                        0.0
                    };
                    origin[i] + f64::from(on_n + on_r + on_u + n[i] as f32 * SURFACE_OFFSET)
                });
                let uv = orient_uv(
                    [raw_uv[0].clamp(0.0, 1.0), raw_uv[1].clamp(0.0, 1.0)],
                    variant,
                );
                vertices.push(CrackVertex {
                    pos,
                    uv,
                    light: face_lights[face],
                });
            }
            indices.extend([base, base + 1, base + 2, base, base + 2, base + 3]);
        }
    }
    (!indices.is_empty()).then_some(CrackOverlay {
        stage,
        vertices,
        indices,
    })
}

#[cfg(test)]
mod tests;
