//! 载具附近的地形：按 16 格一块装进求解器，没有载具在附近就卸掉。
//!
//! 每块是独立的碰撞体，远处装卸不会惊动停在别处的载具。块与块的接缝在装入时就把邻格考虑进去，
//! 滚过接缝不会磕绊。
use crate::cell::{Cell3, DIRS};
use crate::grid::step;
use rapier3d::prelude::{
    ColliderBuilder, ColliderHandle, ColliderSet, IVector, IslandManager, RigidBodySet,
    SharedShape, SoftBodySet, Vector, Voxels,
};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

/// 宿主提供的地形，只读。
pub trait Ground {
    /// 这一格是不是实心。
    fn solid(&self, at: Cell3) -> bool;
    /// 这一格实心方块多耐撞，见 [`crate::Cell::toughness`]。
    fn toughness(&self, at: Cell3) -> f32;
    /// 这一格所在的水面高度；这一格不在水里时，往下 `reach` 格以内最近的水面。没有就返回 `None`。
    fn water(&self, at: Cell3, reach: i32) -> Option<f32>;
    /// 从 `lo` 到 `hi`（都包含）是不是肯定全空。答不上来就返回 `false`，只影响快慢。
    fn empty(&self, lo: Cell3, hi: Cell3) -> bool {
        let _ = (lo, hi);
        false
    }
}

/// 地形块边长。
pub(crate) const SIDE: i32 = 16;
/// 空闲多少步后卸掉。
const KEEP: u64 = 300;
/// 一步最多卸几块。
const DROP: usize = 8;

#[derive(Default)]
struct Chunk {
    /// 全空的块没有碰撞体。
    collider: Option<ColliderHandle>,
    users: u32,
    /// 最后一个用户离开的步数。
    left: u64,
    loaded: bool,
}

/// 改碰撞体要用到的求解器部件。
pub(crate) struct Parts<'a> {
    pub colliders: &'a mut ColliderSet,
    pub islands: &'a mut IslandManager,
    pub bodies: &'a mut RigidBodySet,
    pub soft: &'a mut SoftBodySet,
}

#[derive(Default)]
pub(crate) struct Terrain {
    chunks: BTreeMap<Cell3, Chunk>,
    idle: VecDeque<(u64, Cell3)>,
    dirty: BTreeSet<Cell3>,
}

pub(crate) fn chunk_of(at: Cell3) -> Cell3 {
    at.map(|v| v.div_euclid(SIDE))
}

impl Terrain {
    pub fn loaded(&self) -> usize {
        self.chunks.values().filter(|c| c.loaded).count()
    }

    /// 某一格变了：下一步重装它所在的块，以及贴着它的邻块。
    pub fn change(&mut self, at: Cell3) {
        self.dirty.insert(chunk_of(at));
        for d in DIRS {
            self.dirty.insert(chunk_of(step(at, d)));
        }
    }

    /// 登记一辆载具现在要用哪些块。`had` 是它上次登记的，会改成 `want`。
    pub fn hold(&mut self, had: &mut BTreeSet<Cell3>, want: BTreeSet<Cell3>, now: u64) {
        for c in want.difference(had) {
            self.chunks.entry(*c).or_default().users += 1;
        }
        for c in had.difference(&want) {
            if let Some(k) = self.chunks.get_mut(c) {
                k.users = k.users.saturating_sub(1);
                if k.users == 0 {
                    k.left = now;
                    self.idle.push_back((now, *c));
                }
            }
        }
        *had = want;
    }

    /// 装入一块。已经装过就不动，返回这次有没有真的装。
    pub fn fill(&mut self, p: &mut Parts, ground: &dyn Ground, at: Cell3) -> bool {
        let Some(chunk) = self.chunks.get_mut(&at).filter(|c| !c.loaded) else {
            return false;
        };
        chunk.loaded = true;
        chunk.collider =
            shape(ground, at).map(|s| p.colliders.insert(ColliderBuilder::new(s).friction(0.6)));
        true
    }

    /// 重装改过的块，卸掉空闲太久的块。
    pub fn tidy(&mut self, p: &mut Parts, ground: &dyn Ground, now: u64) {
        for at in std::mem::take(&mut self.dirty) {
            let Some(chunk) = self.chunks.get_mut(&at).filter(|c| c.loaded) else {
                continue;
            };
            let new = shape(ground, at);
            match (chunk.collider, new) {
                (Some(h), Some(s)) => {
                    if let Some(c) = p.colliders.get_mut(h) {
                        c.set_shape(s);
                    }
                }
                (None, Some(s)) => {
                    chunk.collider =
                        Some(p.colliders.insert(ColliderBuilder::new(s).friction(0.6)));
                }
                (Some(h), None) => {
                    chunk.collider = None;
                    p.colliders.remove(h, p.islands, p.bodies, p.soft, true);
                }
                (None, None) => {}
            }
        }
        for _ in 0..DROP {
            let Some(&(t, at)) = self.idle.front() else {
                return;
            };
            if now < t + KEEP {
                return;
            }
            self.idle.pop_front();
            // 中途又有人用过的，等它自己那次离开的记录。
            if self
                .chunks
                .get(&at)
                .is_some_and(|c| c.users == 0 && c.left == t)
            {
                if let Some(h) = self.chunks.remove(&at).and_then(|c| c.collider) {
                    p.colliders.remove(h, p.islands, p.bodies, p.soft, false);
                }
            }
        }
    }
}

/// 一块地形的外形。全空时为 `None`。
fn shape(ground: &dyn Ground, chunk: Cell3) -> Option<SharedShape> {
    let lo = chunk.map(|v| v * SIDE);
    if ground.empty(lo, lo.map(|v| v + SIDE - 1)) {
        return None;
    }
    let take = |a: Cell3, b: Cell3, out: &mut Vec<IVector>| {
        for x in a[0]..b[0] {
            for y in a[1]..b[1] {
                for z in a[2]..b[2] {
                    if ground.solid([x, y, z]) {
                        out.push(IVector::new(x, y, z));
                    }
                }
            }
        }
    };
    let hi = lo.map(|v| v + SIDE);
    let mut cells = Vec::new();
    take(lo, hi, &mut cells);
    if cells.is_empty() {
        return None;
    }
    let mut voxels = Voxels::new(Vector::splat(1.0), &cells);
    // 邻块贴着的那一层只用来判断哪些面被盖住，不进碰撞外形。
    let mut rim = Vec::new();
    for i in 0..3 {
        for side in [lo[i] - 1, hi[i]] {
            let (mut a, mut b) = (lo, hi);
            a[i] = side;
            b[i] = side + 1;
            take(a, b, &mut rim);
        }
    }
    if !rim.is_empty() {
        voxels.combine_voxel_states(
            &mut Voxels::new(Vector::splat(1.0), &rim),
            IVector::splat(0),
        );
    }
    Some(SharedShape::new(voxels))
}
