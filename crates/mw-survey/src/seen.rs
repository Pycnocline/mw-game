//! 玩家已见区块集合，用于勘探层可见性判断。地表地图瓦片归 `mw-map`。
use mw_coord::{coord, Coord};
use std::collections::BTreeSet;

/// 记录玩家已经见过的二维区块坐标集合。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Seen(pub(crate) BTreeSet<[Coord; 2]>);

impl Seen {
    /// 标记以 `chunk` 为中心、切比雪夫半径为 `radius` 的区块范围为已见。
    pub fn mark_around(&mut self, chunk: [Coord; 2], radius: i32) {
        if radius < 0 {
            return;
        }
        let range = |c: Coord| c.saturating_sub(coord(radius))..=c.saturating_add(coord(radius));
        for x in range(chunk[0]) {
            for z in range(chunk[1]) {
                self.0.insert([x, z]);
            }
        }
    }

    /// 返回指定区块是否已被标记为已见。
    pub fn contains(&self, c: [Coord; 2]) -> bool {
        self.0.contains(&c)
    }

    /// 返回已见区块数量。
    pub fn len(&self) -> usize {
        self.0.len()
    }

    /// 返回已见集合是否为空。
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}
