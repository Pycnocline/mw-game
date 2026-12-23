//! 只影响画面的附加画法：蓬松树叶和装饰草按距离决定画不画、画多密。
//!
//! 范围跟着玩家走，只重建画法真的要变的区块；方块、光照和存档都不受影响。

use super::*;
use crate::lod::{bushy_at, cover_at, CoverRings};
use mw_coord::Coord;
use mw_world::{BlockDef, MeshDetail};

/// 两种附加画法的范围，以及各区块现有（或在途）网格的画法。没有记录的区块都没画。
#[derive(Default)]
pub(super) struct Finishes {
    /// 蓬松树叶画到水平多少个区块以内，0 为不画。
    bushy_radius: i32,
    /// 装饰草的三圈范围，全 0 为不画。
    cover_rings: CoverRings,
    drawn: HashMap<ChunkPos, MeshDetail>,
}

impl Finishes {
    fn current(&self, p: ChunkPos) -> MeshDetail {
        self.drawn.get(&p).copied().unwrap_or_default()
    }

    /// 玩家在 `center` 时 `p` 该有的画法。粗网格（`step` 大于 1）什么都不加。
    fn wanted(&self, center: ChunkPos, p: ChunkPos, step: i32) -> MeshDetail {
        if step > 1 {
            return MeshDetail::default();
        }
        let now = self.current(p);
        MeshDetail {
            bushy_leaves: bushy_at(self.bushy_radius, center, p, now.bushy_leaves),
            cover: cover_at(&self.cover_rings, center, p, now.cover),
        }
    }

    /// 即将重建 `p` 的网格：记下并返回这次用的画法。
    pub(super) fn settle(&mut self, center: ChunkPos, p: ChunkPos, step: i32) -> MeshDetail {
        let detail = self.wanted(center, p, step);
        if detail == MeshDetail::default() {
            self.drawn.remove(&p);
        } else {
            self.drawn.insert(p, detail);
        }
        detail
    }

    /// 区块已卸载。
    pub(super) fn forget(&mut self, p: ChunkPos) {
        self.drawn.remove(&p);
    }
}

impl ChunkStreamer {
    /// 玩家换了区块或范围变了：画法要变、且真有那种方块的区块重新网格化。
    pub(super) fn retier_finishes(&mut self) {
        let changed: Vec<ChunkPos> = self
            .mesh_step
            .iter()
            .filter(|(p, step)| {
                let now = self.finishes.current(**p);
                let next = self.finishes.wanted(self.center, **p, **step);
                (next.bushy_leaves != now.bushy_leaves
                    && self.has_block(**p, |d| d.finish.near_only()))
                    || (next.cover != now.cover
                        && self.has_block(**p, |d| d.finish.cover.is_some()))
            })
            .map(|(p, _)| *p)
            .collect();
        self.wanting_mesh.extend(changed);
    }

    fn has_block(&self, pos: ChunkPos, test: impl Fn(&BlockDef) -> bool) -> bool {
        self.world.chunk(pos).is_some_and(|c| {
            c.palette()
                .iter()
                .any(|&id| self.registry.def(id).is_some_and(&test))
        })
    }

    /// 蓬松树叶当前的范围（区块）。
    pub fn bushy_radius(&self) -> i32 {
        self.finishes.bushy_radius
    }

    /// 蓬松树叶画到水平多少个区块以内，0 为不画（默认）；下一次 `update` 起生效。
    pub fn set_bushy(&mut self, radius: i32) {
        if self.finishes.bushy_radius != radius {
            self.finishes.bushy_radius = radius;
            self.tiered_at = ChunkPos::new(Coord::MIN, 0, 0);
        }
    }

    /// 装饰草当前的三圈范围。
    pub fn cover_rings(&self) -> CoverRings {
        self.finishes.cover_rings
    }

    /// 装饰草的三圈范围，见 [`crate::cover_rings`]；全 0 为不画（默认）。下一次 `update` 起生效。
    pub fn set_cover(&mut self, rings: CoverRings) {
        if self.finishes.cover_rings != rings {
            self.finishes.cover_rings = rings;
            self.tiered_at = ChunkPos::new(Coord::MIN, 0, 0);
        }
    }
}
