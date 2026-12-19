//! 管线对世界事件的筛选：无关方块变化不触发整网重建。
use mw_world::BlockPos;
use std::collections::{BTreeMap, BTreeSet};

/// `p` 的六个邻格里有没有已知的管格。
pub(super) fn touches(cells: &BTreeSet<BlockPos>, p: BlockPos) -> bool {
    [
        [1, 0, 0],
        [-1, 0, 0],
        [0, 1, 0],
        [0, -1, 0],
        [0, 0, 1],
        [0, 0, -1],
    ]
    .iter()
    .any(|s| cells.contains(&p.offset(*s)))
}

/// 记下一次方块变化对管格集合的影响，返回是否需要重建线路。
/// 无关方块不触发重建；管子旁边的方块可能是端点，换了要重新判断两端。
pub(super) fn track(
    cells: &mut BTreeSet<BlockPos>,
    pos: BlockPos,
    was_pipe: bool,
    is_pipe: bool,
) -> bool {
    if is_pipe {
        cells.insert(pos);
        true
    } else if cells.remove(&pos) || was_pipe {
        true
    } else {
        touches(cells, pos)
    }
}

/// 各线的格子互不相交，首格唯一：按首格索引旧线，避免重建时逐条线性查找。
pub(super) fn head_index(
    heads: impl Iterator<Item = Option<BlockPos>>,
) -> BTreeMap<BlockPos, usize> {
    heads
        .enumerate()
        .filter_map(|(i, h)| Some((h?, i)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_pipe_and_adjacent_changes_dirty_the_runs() {
        let mut cells = BTreeSet::new();
        let a = BlockPos::new(0, 0, 0);
        assert!(track(&mut cells, a, false, true), "新管子");
        assert!(
            !track(&mut cells, BlockPos::new(50, 0, 0), false, false),
            "远处无关方块"
        );
        assert!(
            track(&mut cells, BlockPos::new(1, 0, 0), false, false),
            "管子旁边的端点"
        );
        assert!(track(&mut cells, a, true, false), "拆管子");
        assert!(cells.is_empty());
        assert!(
            !track(&mut cells, BlockPos::new(1, 0, 0), false, false),
            "管子拆后旁边不再相关"
        );
    }
}
