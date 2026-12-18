//! 导电格上的广度遍历与最近路径。等长路径取坐标序列最小的一条。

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
pub(crate) fn distances(comp: &BTreeSet<Cell>, sources: &BTreeSet<Cell>) -> BTreeMap<Cell, u32> {
    let mut dist: BTreeMap<Cell, u32> = sources.iter().map(|&c| (c, 0)).collect();
    let mut queue: VecDeque<Cell> = sources.iter().copied().collect();
    while let Some(c) = queue.pop_front() {
        for n in neighbors(c) {
            if comp.contains(&n) && !dist.contains_key(&n) {
                dist.insert(n, dist[&c] + 1);
                queue.push_back(n);
            }
        }
    }
    dist
}

/// 从 `from` 走向距离为 0 的格：每步取距离减 1 的邻格中坐标最小者。
fn walk(dist: &BTreeMap<Cell, u32>, from: Cell) -> Vec<Cell> {
    let mut path = vec![from];
    let mut cur = from;
    while dist[&cur] > 0 {
        cur = neighbors(cur)
            .into_iter()
            .filter(|n| dist.get(n) == Some(&(dist[&cur] - 1)))
            .min()
            .unwrap();
        path.push(cur);
    }
    path
}

/// 设备到源集合的最近路径，从设备一侧开始。等长时取坐标序列最小的一条。
pub(crate) fn route(dist: &BTreeMap<Cell, u32>, at: Cell) -> Option<Vec<Cell>> {
    let best = neighbors(at)
        .into_iter()
        .filter(|n| dist.contains_key(n))
        .map(|n| dist[&n])
        .min()?;
    neighbors(at)
        .into_iter()
        .filter(|n| dist.get(n) == Some(&best))
        .map(|n| walk(dist, n))
        .min()
}
