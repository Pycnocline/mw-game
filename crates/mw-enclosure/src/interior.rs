//! 内部空间的游程表示。

use mw_world::{BlockPos, Coord};
use std::collections::BTreeMap;

/// 一列里的一段连续内部格，`lo..=hi`。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Run {
    /// 列的 x。
    pub x: Coord,
    /// 列的 z。
    pub z: Coord,
    /// 最低内部格。
    pub lo: Coord,
    /// 最高内部格。
    pub hi: Coord,
}

impl Run {
    /// 段内格数。
    pub fn len(&self) -> u64 {
        u64::from(self.hi.abs_diff(self.lo)) + 1
    }

    /// 游程至少含一格，恒为 `false`。
    pub fn is_empty(&self) -> bool {
        false
    }
}

/// 一间空间的内部：每列若干段，按 (x, z) 与高度排序，可逐项比较。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Interior {
    columns: BTreeMap<(Coord, Coord), Vec<(Coord, Coord)>>,
    cells: u64,
}

impl Interior {
    /// 由保存的游程重建。调用方保证同一列内各段不重叠。
    pub fn from_runs(runs: impl IntoIterator<Item = Run>) -> Self {
        let mut out = Self::default();
        for run in runs {
            out.insert(run);
        }
        out
    }

    pub(crate) fn insert(&mut self, run: Run) {
        let column = self.columns.entry((run.x, run.z)).or_default();
        let at = column.partition_point(|&(lo, _)| lo < run.lo);
        column.insert(at, (run.lo, run.hi));
        self.cells += run.len();
    }

    /// 某列中包含高度 `y` 的段的上端。
    pub(crate) fn top_at(&self, x: Coord, y: Coord, z: Coord) -> Option<Coord> {
        let column = self.columns.get(&(x, z))?;
        let at = column.partition_point(|&(lo, _)| lo <= y);
        let &(_, hi) = column.get(at.checked_sub(1)?)?;
        (y <= hi).then_some(hi)
    }

    /// 某列里的各段（含两端），由低到高；没有时为空。
    pub fn column(&self, x: Coord, z: Coord) -> &[(Coord, Coord)] {
        self.columns.get(&(x, z)).map_or(&[], Vec::as_slice)
    }

    /// 该格是否在内部。
    pub fn contains(&self, pos: BlockPos) -> bool {
        self.top_at(pos.x, pos.y, pos.z).is_some()
    }

    /// 内部格数。
    pub fn cells(&self) -> u64 {
        self.cells
    }

    /// 占用的列数，可当作占地面积。
    pub fn columns(&self) -> usize {
        self.columns.len()
    }

    /// 按固定顺序列出全部游程。
    pub fn runs(&self) -> impl Iterator<Item = Run> + '_ {
        self.columns
            .iter()
            .flat_map(|(&(x, z), column)| column.iter().map(move |&(lo, hi)| Run { x, z, lo, hi }))
    }

    /// 包围盒的两个对角；空内部返回 `None`。
    pub fn bounds(&self) -> Option<(BlockPos, BlockPos)> {
        let mut runs = self.runs();
        let first = runs.next()?;
        let mut min = BlockPos::new(first.x, first.lo, first.z);
        let mut max = BlockPos::new(first.x, first.hi, first.z);
        for r in runs {
            min = BlockPos::new(min.x.min(r.x), min.y.min(r.lo), min.z.min(r.z));
            max = BlockPos::new(max.x.max(r.x), max.y.max(r.hi), max.z.max(r.z));
        }
        Some((min, max))
    }
}
