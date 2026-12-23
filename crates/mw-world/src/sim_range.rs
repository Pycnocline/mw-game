//! 模拟距离范围：玩家水平模拟半径并集与外部强制加载区块集合的合并查询。
//!
//! 本模块只提供纯数据与查询方法，不涉及加载票存储或命令（预留给后续强制加载票接入）。

use crate::ChunkPos;
use mw_coord::{delta, Coord};
use std::collections::BTreeSet;

/// 有效局部模拟范围：`各玩家水平模拟半径之并集 ∪ 外部强制加载区块集合`。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SimRange {
    centers: Vec<ChunkPos>,
    radius_h: u32,
    forced: BTreeSet<ChunkPos>,
}

impl SimRange {
    /// 以中心区块列表、水平模拟半径（区块）和外部强制加载区块集合构造有效范围。
    pub fn new(centers: Vec<ChunkPos>, radius_h: u32, forced: BTreeSet<ChunkPos>) -> Self {
        Self {
            centers,
            radius_h,
            forced,
        }
    }

    /// 没有任何玩家中心也没有强制加载区块的空范围。
    pub fn empty() -> Self {
        Self::default()
    }

    /// 当前水平模拟半径（区块）。
    pub fn radius_h(&self) -> u32 {
        self.radius_h
    }

    /// 当前叠加的外部强制加载区块集合。
    pub fn forced(&self) -> &BTreeSet<ChunkPos> {
        &self.forced
    }

    /// 替换外部强制加载区块集合。
    pub fn set_forced(&mut self, forced: BTreeSet<ChunkPos>) {
        self.forced = forced;
    }

    /// 某区块是否在玩家模拟范围并集或外部强制加载区块集合内。
    pub fn contains(&self, pos: ChunkPos) -> bool {
        self.forced.contains(&pos)
            || self.centers.iter().any(|c| {
                let near = |a, b| delta(a, b).unsigned_abs() <= self.radius_h;
                near(c.x, pos.x) && near(c.z, pos.z)
            })
    }

    /// 某区块坐标数组 `[x, y, z]` 是否在有效模拟范围内。
    pub fn contains_arr(&self, pos: [Coord; 3]) -> bool {
        self.contains(ChunkPos::new(pos[0], pos[1], pos[2]))
    }

    /// 从已加载区块集合中筛出有效模拟区块，并叠加全部强制加载区块。
    pub fn active_chunks(&self, loaded: impl IntoIterator<Item = ChunkPos>) -> BTreeSet<ChunkPos> {
        let mut out = self.forced.clone();
        for c in loaded {
            if self.contains(c) {
                out.insert(c);
            }
        }
        out
    }

    /// 同 [`Self::active_chunks`]，返回 `[Coord; 3]` 集合供物理/掉落域直接使用。
    pub fn active_pos_set(
        &self,
        loaded: impl IntoIterator<Item = ChunkPos>,
    ) -> BTreeSet<[Coord; 3]> {
        self.active_chunks(loaded)
            .into_iter()
            .map(|c| [c.x, c.y, c.z])
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn player_radius_uses_chebyshev_horizontal_distance_and_unions_forced() {
        let range = SimRange::new(
            vec![ChunkPos::new(0, 0, 0), ChunkPos::new(20, 3, 0)],
            4,
            BTreeSet::from([ChunkPos::new(50, -2, -50)]),
        );
        assert!(range.contains(ChunkPos::new(0, 0, 0)));
        assert!(range.contains(ChunkPos::new(4, 9, -4)));
        assert!(!range.contains(ChunkPos::new(5, 0, 0)));
        assert!(range.contains(ChunkPos::new(16, 0, 4)));
        assert!(range.contains(ChunkPos::new(50, -2, -50)));
        assert!(!range.contains(ChunkPos::new(50, 0, -50)));

        let loaded = [
            ChunkPos::new(2, 0, 2),
            ChunkPos::new(10, 0, 0),
            ChunkPos::new(50, -2, -50),
        ];
        let active = range.active_chunks(loaded);
        assert!(active.contains(&ChunkPos::new(2, 0, 2)));
        assert!(!active.contains(&ChunkPos::new(10, 0, 0)));
        assert!(active.contains(&ChunkPos::new(50, -2, -50)));
    }
}
