use crate::cell::{cell_at, CellVec};
use crate::collide::Aabb;
use crate::voxel::{Bend, Medium, VoxelView};
use glam::{DVec3, Vec3};
use mw_coord::Coord;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hit {
    pub cell: CellVec,
    /// 射线进入的面的外法线。起点在方块内时为零向量。
    pub normal: CellVec,
    pub distance: f32,
}

impl Hit {
    /// 贴面放置时的目标格。
    pub fn adjacent(&self) -> CellVec {
        self.cell + self.normal
    }
}

/// 弯格子里每段视线的长度，格。段内当作直线，圆角半径 6 格时偏差约千分之一格。
const PIECE: f32 = 0.25;

/// 准星射线。弯的格子里视线在真实空间仍是直的，在格子里是一条弧，分成小段逐段找。
/// 命中距离是真实距离。直格子等同 [`raycast_straight`]。
pub fn raycast<V: VoxelView + ?Sized>(
    v: &V,
    origin: impl Into<DVec3>,
    dir: Vec3,
    reach: f32,
) -> Option<Hit> {
    let origin = origin.into();
    match v.bend() {
        None => raycast_straight(v, origin, dir, reach),
        Some(bend) => raycast_bent(v, bend, origin, dir.try_normalize()?, reach),
    }
}

fn raycast_bent<V: VoxelView + ?Sized>(
    v: &V,
    bend: &dyn Bend,
    origin: DVec3,
    dir: Vec3,
    reach: f32,
) -> Option<Hit> {
    let (mut from, mut done) = (origin, 0.0);
    while done < reach {
        let piece = PIECE.min(reach - done);
        let to = bend.sight(origin, dir, done + piece);
        let (step, len) = ((to - from).as_vec3(), (to - from).length() as f32);
        if let Some(mut hit) = raycast_straight(v, from, step, len) {
            // 分段点恰好压在方块面上时会算成“起点在方块里”，退回一点再找，取得朝外的面。
            if hit.normal == CellVec::ZERO && done > 0.0 {
                let back = from - step.as_dvec3() * 0.01;
                let again = raycast_straight(v, back, step, len);
                hit.normal = again.map_or(CellVec::ZERO, |h| h.normal);
            }
            hit.distance = done + piece * (hit.distance / len).min(1.0);
            return Some(hit);
        }
        from = to;
        done += piece;
    }
    None
}

/// 逐格推进的体素射线。液体不可选中，起点所在的实心格算作命中；植物这类不实心但可选的格子也会被命中。
/// 非整格方块按 [`VoxelView::selection_boxes`] 判定，射线从空隙穿过时继续向后找。
pub fn raycast_straight<V: VoxelView + ?Sized>(
    v: &V,
    origin: DVec3,
    dir: Vec3,
    reach: f32,
) -> Option<Hit> {
    let dir = dir.try_normalize()?;
    let mut cell = cell_at(origin);
    if v.medium(cell) == Medium::Solid {
        let inside = Hit {
            cell,
            normal: CellVec::ZERO,
            distance: 0.0,
        };
        match v.selection_boxes(cell) {
            None => return Some(inside),
            Some(boxes) => {
                if let Some(hit) =
                    hit_boxes(&boxes, cell, origin, dir).filter(|h| h.distance <= reach)
                {
                    return Some(hit);
                }
            }
        }
    }
    let step = CellVec::new(
        dir.x.signum() as Coord,
        dir.y.signum() as Coord,
        dir.z.signum() as Coord,
    );
    let mut next = Vec3::splat(f32::INFINITY);
    let mut delta = Vec3::splat(f32::INFINITY);
    for a in 0..3 {
        if dir[a] != 0.0 {
            let face = cell[a] + Coord::from(step[a] > 0);
            next[a] = (face as f64 - origin[a]) as f32 / dir[a];
            delta[a] = 1.0 / dir[a].abs();
        }
    }
    loop {
        let a = if next.x <= next.y && next.x <= next.z {
            0
        } else if next.y <= next.z {
            1
        } else {
            2
        };
        let t = next[a];
        if !t.is_finite() || t > reach {
            return None;
        }
        cell[a] += step[a];
        next[a] += delta[a];
        if v.medium(cell) == Medium::Solid || v.selectable(cell) {
            let Some(boxes) = v.selection_boxes(cell) else {
                let mut normal = CellVec::ZERO;
                normal[a] = -step[a];
                return Some(Hit {
                    cell,
                    normal,
                    distance: t,
                });
            };
            if let Some(hit) = hit_boxes(&boxes, cell, origin, dir).filter(|h| h.distance <= reach)
            {
                return Some(hit);
            }
        }
    }
}

/// 射线最先碰到的盒子面。起点在盒内时法线为零。`dir` 须为单位向量。
fn hit_boxes(boxes: &[Aabb], cell: CellVec, origin: DVec3, dir: Vec3) -> Option<Hit> {
    let local = (origin - cell.as_dvec3()).as_vec3();

    boxes
        .iter()
        .filter_map(|b| {
            let (min, max) = (b.min.as_vec3(), b.max.as_vec3());
            let (mut enter, mut exit) = (f32::NEG_INFINITY, f32::INFINITY);
            let mut axis = 0;
            for a in 0..3 {
                if dir[a] == 0.0 {
                    if local[a] < min[a] || local[a] > max[a] {
                        return None;
                    }
                    continue;
                }
                let t0 = (min[a] - local[a]) / dir[a];
                let t1 = (max[a] - local[a]) / dir[a];
                if t0.min(t1) > enter {
                    enter = t0.min(t1);
                    axis = a;
                }
                exit = exit.min(t0.max(t1));
            }
            if enter > exit || exit < 0.0 {
                return None;
            }
            let mut normal = CellVec::ZERO;
            if enter > 0.0 {
                normal[axis] = -(dir[axis].signum() as Coord);
            }
            Some(Hit {
                cell,
                normal,
                distance: enter.max(0.0),
            })
        })
        .min_by(|a, b| a.distance.total_cmp(&b.distance))
}
