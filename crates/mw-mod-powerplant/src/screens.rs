//! 信息屏：连成一片的屏是一面墙，墙上的屏一列列分给附近的发电设备，设备在转就亮、停着就变色。
//! 屏比设备多时平均分，一台占几块；屏少时只显示排在前面的。

use crate::client::Plant;
use crate::station::roster;
use mw_world::glow::{glow_of, Glow};
use mw_world::{BlockAccess, BlockId, BlockPos, BlockRegistry};
use std::collections::{BTreeMap, BTreeSet};

/// 信息屏方块。
pub const SCREEN_BLOCK: &str = "base:info_screen";

const SIDES: [[i32; 3]; 6] = [
    [1, 0, 0],
    [-1, 0, 0],
    [0, 1, 0],
    [0, -1, 0],
    [0, 0, 1],
    [0, 0, -1],
];

/// 附近没有设备多久以后屏才变暗（毫秒）。读档或走近时屏先载入、设备后成形，这段时间保持原样。
const DARK_AFTER_MS: u64 = 10_000;

/// 一面墙。
struct Wall {
    cells: Vec<BlockPos>,
    /// 从什么时候起附近没有设备。
    empty_since: Option<u64>,
}

/// 世界里的信息屏，按墙分好。
#[derive(Default)]
pub(crate) struct Screens {
    glow: Option<Glow>,
    cells: BTreeSet<BlockPos>,
    /// 每面墙的屏，一列列排、每列从上往下；屏有增减时重分。
    walls: Vec<Wall>,
    stale: bool,
}

/// `screens` 块屏里的第 `i` 块归 `machines` 台里的第几台。
fn share(i: usize, screens: usize, machines: usize) -> usize {
    if screens > machines {
        i * machines / screens
    } else {
        i
    }
}

impl Screens {
    pub(crate) fn new(blocks: &dyn BlockRegistry) -> Self {
        Self {
            glow: glow_of(blocks, SCREEN_BLOCK),
            ..Self::default()
        }
    }

    pub(crate) fn is_screen(&self, block: BlockId) -> bool {
        self.glow
            .is_some_and(|g| [g.base, g.ready, g.lit].contains(&block))
    }

    /// 这一格现在是 `block`。
    pub(crate) fn observe(&mut self, pos: BlockPos, block: BlockId) {
        let changed = match self.is_screen(block) {
            true => self.cells.insert(pos),
            false => self.cells.remove(&pos),
        };
        self.stale |= changed;
    }

    /// 屏有增减后重新分墙。
    pub(crate) fn regroup(&mut self) {
        if !std::mem::take(&mut self.stale) {
            return;
        }
        let mut left = self.cells.clone();
        self.walls.clear();
        while let Some(first) = left.pop_first() {
            let (mut wall, mut next) = (vec![first], vec![first]);
            while let Some(at) = next.pop() {
                for d in SIDES {
                    let p = at.offset(d);
                    if left.remove(&p) {
                        wall.push(p);
                        next.push(p);
                    }
                }
            }
            wall.sort_unstable_by_key(|p| (p.x, p.z, -p.y));
            self.walls.push(Wall {
                cells: wall,
                empty_since: None,
            });
        }
    }

    /// 某块屏对应的设备，和用来数设备的那面墙的第一格。
    pub(crate) fn shown(
        &self,
        screen: BlockPos,
        rows: &BTreeMap<BlockPos, Plant>,
    ) -> Option<(BlockPos, BlockPos)> {
        let find = |w: &Wall| Some((w.cells.iter().position(|&p| p == screen)?, w.cells.len()));
        let (wall, (i, len)) = self.walls.iter().find_map(|w| Some((w, find(w)?)))?;
        let origin = wall.cells[0];
        let roster = roster(rows, origin);
        Some((origin, *roster.get(share(i, len, roster.len()))?))
    }

    /// 该换外观的屏。没分到设备的屏是暗的。
    pub(crate) fn edits(
        &mut self,
        now_ms: u64,
        world: &impl BlockAccess,
        rows: &BTreeMap<BlockPos, Plant>,
        running: impl Fn(&Plant) -> bool,
    ) -> Vec<(BlockPos, BlockId)> {
        let Some(g) = self.glow else {
            return Vec::new();
        };
        let mut out = Vec::new();
        for wall in &mut self.walls {
            let roster = roster(rows, wall.cells[0]);
            if roster.is_empty() {
                let since = *wall.empty_since.get_or_insert(now_ms);
                if now_ms.saturating_sub(since) < DARK_AFTER_MS {
                    continue;
                }
            } else {
                wall.empty_since = None;
            }
            let wall = &wall.cells;
            for (i, &pos) in wall.iter().enumerate() {
                let want = match roster
                    .get(share(i, wall.len(), roster.len()))
                    .and_then(|p| rows.get(p))
                {
                    None => g.base,
                    Some(plant) if running(plant) => g.lit,
                    Some(_) => g.ready,
                };
                // 没载入的格不改。
                if world
                    .block(pos)
                    .is_some_and(|b| b != want && [g.base, g.ready, g.lit].contains(&b))
                {
                    out.push((pos, want));
                }
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::share;

    #[test]
    fn spare_screens_are_spread_over_the_machines() {
        let map = |screens, machines| -> Vec<usize> {
            (0..screens).map(|i| share(i, screens, machines)).collect()
        };
        assert_eq!(map(6, 3), [0, 0, 1, 1, 2, 2]);
        assert_eq!(map(3, 2), [0, 0, 1]);
        assert_eq!(map(2, 5), [0, 1]);
    }
}
