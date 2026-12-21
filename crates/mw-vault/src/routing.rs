//! 导电格上的邻接与广度遍历。

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use crate::Cell;

pub(crate) fn neighbors(c: Cell) -> [Cell; 6] {
    let [x, y, z] = c;
    [
        [x - 1, y, z],
        [x + 1, y, z],
        [x, y - 1, z],
        [x, y + 1, z],
        [x, y, z - 1],
        [x, y, z + 1],
    ]
}

/// 以 `sources` 为 0 的广度遍历，只走 `comp` 里的格。
pub(crate) fn distances<I: Iterator<Item = Cell>>(
    comp: &BTreeSet<Cell>,
    sources: &BTreeSet<Cell>,
    around: impl Fn(Cell) -> I,
) -> BTreeMap<Cell, u32> {
    let mut dist: BTreeMap<Cell, u32> = sources.iter().map(|&c| (c, 0)).collect();
    let mut queue: VecDeque<Cell> = sources.iter().copied().collect();
    while let Some(c) = queue.pop_front() {
        for n in around(c) {
            if comp.contains(&n) && !dist.contains_key(&n) {
                dist.insert(n, dist[&c] + 1);
                queue.push_back(n);
            }
        }
    }
    dist
}
