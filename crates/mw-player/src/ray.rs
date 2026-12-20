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
pub fn raycast<V: VoxelView + ?Sized>(v: &V, origin: Vec3, dir: Vec3, reach: f32) -> Option<Hit> {
    let dir = dir.try_normalize()?;
    let mut cell = origin.floor().as_ivec3();
    if v.medium(cell) == Medium::Solid {
        return Some(Hit {
            cell,
            normal: IVec3::ZERO,
            distance: 0.0,
        });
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
            let mut normal = IVec3::ZERO;
            normal[a] = -step[a];
            return Some(Hit {
                cell,
                normal,
                distance: t,
            });
        }
    }
}
