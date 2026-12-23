//! 轴对齐盒与体素的碰撞。每个实心格是 `[格, 格 + (1, 高度, 1)]` 的盒子。

use crate::cell::{cell_at, CellVec};
use crate::voxel::{Medium, VoxelView};
use glam::DVec3;
use mw_coord::Coord;

const EPS: f64 = 1e-4;
/// 碰撞后与障碍保留的间隙，避免浮点误差使盒子嵌入方块。
const SKIN: f64 = 1e-4;

#[derive(Clone, Copy, Debug)]
pub struct Aabb {
    pub min: DVec3,
    pub max: DVec3,
}

impl Aabb {
    /// 以脚底中心、半宽和高度构造。
    pub fn from_feet(pos: impl Into<DVec3>, radius: f32, height: f32) -> Self {
        let pos = pos.into();
        let (radius, height) = (f64::from(radius), f64::from(height));
        Self {
            min: pos - DVec3::new(radius, 0.0, radius),
            max: pos + DVec3::new(radius, height, radius),
        }
    }

    pub fn overlaps_cell(&self, cell: CellVec) -> bool {
        let lo = cell.as_dvec3();
        self.min.cmplt(lo + DVec3::ONE).all() && self.max.cmpgt(lo).all()
    }
}

fn span(lo: f64, hi: f64) -> (Coord, Coord) {
    ((lo + EPS).floor() as Coord, (hi - EPS).floor() as Coord)
}

fn cells(lo: DVec3, hi: DVec3, exact: Option<usize>, b: &Aabb) -> impl Iterator<Item = CellVec> {
    let r = |a: usize| {
        if exact == Some(a) {
            (lo[a].floor() as Coord, hi[a].floor() as Coord)
        } else {
            span(b.min[a], b.max[a])
        }
    };
    let (x, y, z) = (r(0), r(1), r(2));
    (x.0..=x.1).flat_map(move |i| {
        (y.0..=y.1).flat_map(move |j| (z.0..=z.1).map(move |k| CellVec::new(i, j, k)))
    })
}

/// 实心格实际挡人的盒子，世界坐标。
fn solids<V: VoxelView + ?Sized>(v: &V, c: CellVec) -> impl Iterator<Item = Aabb> {
    let boxes = (v.medium(c) == Medium::Solid).then(|| {
        v.collision_boxes(c).unwrap_or_else(|| {
            vec![Aabb {
                min: DVec3::ZERO,
                max: DVec3::new(1.0, f64::from(v.solid_height(c)), 1.0),
            }]
        })
    });
    boxes
        .into_iter()
        .flatten()
        .map(move |b| b.translated(c.as_dvec3()))
}

/// 下方一格的高方块（栅栏）也会伸进盒子，查格子时多看一层。
fn reaching(b: &Aabb) -> Aabb {
    Aabb {
        min: b.min - DVec3::Y * 0.5,
        max: b.max,
    }
}

/// 盒子是否与任何实心格相交。
pub fn any_solid<V: VoxelView + ?Sized>(v: &V, b: &Aabb) -> bool {
    cells(b.min, b.max, None, &reaching(b)).any(|c| {
        solids(v, c).any(|s| (0..3).all(|a| b.min[a] < s.max[a] - EPS && b.max[a] > s.min[a] + EPS))
    })
}

/// 采样点浸在液体液面以下时返回该介质种类（水或熔岩）。
pub fn liquid_at_medium<V: VoxelView + ?Sized>(v: &V, p: DVec3) -> Option<Medium> {
    let c = cell_at(p);
    let m = v.medium(c);
    (m.is_liquid() && (p.y - c.y as f64) < f64::from(v.fluid_height(c))).then_some(m)
}

/// 采样点是否位于液体液面以下。
pub fn liquid_at<V: VoxelView + ?Sized>(v: &V, p: DVec3) -> bool {
    liquid_at_medium(v, p).is_some()
}

/// 判断身体处的液体状态：返回 `(游泳介质, 是否踩在浅水中)`。
/// 液面低于半格的流动水只减速行走，不进入游泳状态。
pub fn body_liquid<V: VoxelView + ?Sized>(v: &V, feet: DVec3) -> (Option<Medium>, bool) {
    let sample = feet + DVec3::Y * 0.4;
    let cell = cell_at(sample);
    let feet_cell = cell_at(feet + DVec3::Y * 0.05);
    let m = v.medium(cell);
    if m.is_liquid() {
        let h = v.fluid_height(cell);
        if cell == cell_at(feet) && h < 0.5 {
            let shallow = (feet.y + 0.05 - cell.y as f64) < f64::from(h);
            return (None, shallow);
        }
        if (sample.y - cell.y as f64) < f64::from(h) {
            return (Some(m), false);
        }
    }
    let fm = v.medium(feet_cell);
    let shallow = fm.is_liquid()
        && (feet.y + 0.05 - feet_cell.y as f64) < f64::from(v.fluid_height(feet_cell));
    (None, shallow)
}

/// 沿一个轴移动 `delta`，返回不穿过实心格的最大位移。
pub fn sweep<V: VoxelView + ?Sized>(v: &V, b: &Aabb, axis: usize, delta: f64) -> f64 {
    if delta == 0.0 {
        return 0.0;
    }
    let (mut lo, mut hi) = (b.min, b.max);
    if delta > 0.0 {
        hi[axis] += delta;
    } else {
        lo[axis] += delta;
    }
    let mut allowed = delta;
    lo.y -= 0.5;
    for s in cells(lo, hi, Some(axis), &reaching(b)).flat_map(|c| solids(v, c)) {
        let overlap = (0..3)
            .filter(|&a| a != axis)
            .all(|a| b.min[a] < s.max[a] - EPS && b.max[a] > s.min[a] + EPS);
        if !overlap {
            continue;
        }
        if delta > 0.0 {
            let gap = s.min[axis] - b.max[axis];
            if gap >= -EPS {
                allowed = allowed.min(gap);
            }
        } else {
            let gap = s.max[axis] - b.min[axis];
            if gap <= EPS {
                allowed = allowed.max(gap);
            }
        }
    }
    if allowed == delta {
        delta
    } else if delta > 0.0 {
        (allowed - SKIN).max(0.0)
    } else {
        (allowed + SKIN).min(0.0)
    }
}

/// 盒子正下方 `depth` 内是否有支撑。
pub fn supported<V: VoxelView + ?Sized>(v: &V, b: &Aabb, depth: f64) -> bool {
    sweep(v, b, 1, -depth) > -depth
}

impl Aabb {
    pub fn translated(&self, d: DVec3) -> Self {
        Self {
            min: self.min + d,
            max: self.max + d,
        }
    }
}
