use crate::collide::Aabb;
use crate::voxel::{Medium, VoxelView};
use glam::{IVec3, Vec3};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hit {
    pub cell: IVec3,
    /// 射线进入的面的外法线。起点在方块内时为零向量。
    pub normal: IVec3,
    pub distance: f32,
}

impl Hit {
    /// 贴面放置时的目标格。
    pub fn adjacent(&self) -> IVec3 {
        self.cell + self.normal
    }
}

/// 逐格推进的体素射线。液体不可选中，起点所在的实心格算作命中；植物这类不实心但可选的格子也会被命中。
/// 非整格方块按 [`VoxelView::selection_boxes`] 判定，射线从空隙穿过时继续向后找。
pub fn raycast<V: VoxelView + ?Sized>(v: &V, origin: Vec3, dir: Vec3, reach: f32) -> Option<Hit> {
    let dir = dir.try_normalize()?;
    let mut cell = origin.floor().as_ivec3();
    if v.medium(cell) == Medium::Solid {
        let inside = Hit {
            cell,
            normal: IVec3::ZERO,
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
    let step = IVec3::new(
        dir.x.signum() as i32,
        dir.y.signum() as i32,
        dir.z.signum() as i32,
    );
    let mut next = Vec3::splat(f32::INFINITY);
    let mut delta = Vec3::splat(f32::INFINITY);
    for a in 0..3 {
        if dir[a] != 0.0 {
            let face = cell[a] + i32::from(step[a] > 0);
            next[a] = (face as f32 - origin[a]) / dir[a];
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
                let mut normal = IVec3::ZERO;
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
fn hit_boxes(boxes: &[Aabb], cell: IVec3, origin: Vec3, dir: Vec3) -> Option<Hit> {
    let local = origin - cell.as_vec3();
    boxes
        .iter()
        .filter_map(|b| {
            let (mut enter, mut exit) = (f32::NEG_INFINITY, f32::INFINITY);
            let mut axis = 0;
            for a in 0..3 {
                if dir[a] == 0.0 {
                    if local[a] < b.min[a] || local[a] > b.max[a] {
                        return None;
                    }
                    continue;
                }
                let t0 = (b.min[a] - local[a]) / dir[a];
                let t1 = (b.max[a] - local[a]) / dir[a];
                if t0.min(t1) > enter {
                    enter = t0.min(t1);
                    axis = a;
                }
                exit = exit.min(t0.max(t1));
            }
            if enter > exit || exit < 0.0 {
                return None;
            }
            let mut normal = IVec3::ZERO;
            if enter > 0.0 {
                normal[axis] = -(dir[axis].signum() as i32);
            }
            Some(Hit {
                cell,
                normal,
                distance: enter.max(0.0),
            })
        })
        .min_by(|a, b| a.distance.total_cmp(&b.distance))
}
