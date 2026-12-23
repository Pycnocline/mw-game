//! 飞行前的探测：沿一个方向能走多远，四周最近的方块有多远。

use super::Shape;
use crate::cell::{cell_at, CellVec};
use crate::voxel::{Medium, VoxelView};
use glam::{DVec3, Vec3};
use mw_coord::Coord;

fn solid<V: VoxelView + ?Sized>(v: &V, c: CellVec) -> bool {
    v.medium(c) == Medium::Solid
}

/// 从 `origin` 沿单位向量 `dir` 到第一个实心格的距离，最多 `max`。
fn ray<V: VoxelView + ?Sized>(v: &V, origin: DVec3, dir: Vec3, max: f32) -> f32 {
    let mut cell = cell_at(origin);
    if solid(v, cell) {
        return 0.0;
    }
    let mut next = Vec3::splat(f32::INFINITY);
    let mut delta = Vec3::splat(f32::INFINITY);
    let mut step = CellVec::ZERO;
    for a in 0..3 {
        if dir[a] != 0.0 {
            step[a] = dir[a].signum() as Coord;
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
        if t >= max {
            return max;
        }
        cell[a] += step[a];
        next[a] += delta[a];
        if solid(v, cell) {
            return t;
        }
    }
}

/// 整个身体沿 `dir` 能走多远：取身体八个角和中心各一条射线里最短的。
pub(super) fn clearance<V: VoxelView + ?Sized>(v: &V, b: Shape, dir: Vec3, max: f32) -> f32 {
    if dir == Vec3::ZERO {
        return max;
    }
    let r = b.radius * 0.95;
    let center = b.feet + DVec3::Y * f64::from(b.height * 0.5);
    let mut best = ray(v, center, dir, max);
    for x in [-r, r] {
        for y in [0.05, b.height - 0.05] {
            for z in [-r, r] {
                best = best.min(ray(v, b.feet + Vec3::new(x, y, z).as_dvec3(), dir, max));
            }
        }
    }
    best
}

/// 四周最近的方块有多远：向六个面和八个斜角各探一次。
pub(super) fn surroundings<V: VoxelView + ?Sized>(v: &V, b: Shape, max: f32) -> f32 {
    let center = b.feet + DVec3::Y * f64::from(b.height * 0.5);
    let axes = [Vec3::X, Vec3::Y, Vec3::Z, -Vec3::X, -Vec3::Y, -Vec3::Z];
    let diagonals = (0..8).map(|i| {
        let s = |bit: i32| if i & bit == 0 { 1.0 } else { -1.0 };
        Vec3::new(s(1), s(2), s(4)).normalize()
    });
    axes.into_iter()
        .chain(diagonals)
        .fold(max, |near, d| near.min(ray(v, center, d, near)))
}
