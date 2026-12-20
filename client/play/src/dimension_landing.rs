//! 额外维度里的落点搜索：在目标维度里找一处能站稳的地面。
//!
//! 区块是异步载入的，所以搜索逐帧进行：玩家停在候选列的探测高度上，等这一列窗口内的区块
//! 全部载入，再自上而下找第一处“脚下是实心、身体两格是空气”的位置。窗口顶是实心就整体上移，
//! 窗口里没有地面就整体下移；这一列找不到就换下一列（方形螺旋，间距 5 格）。
//! 全部失败或久等不到区块，退回按起点普通传送，由 `settle_teleport` 抬出方块。

use crate::game::VoxelGame;
use glam::Vec3;
use mw_world::{BlockPos, BlockRegistry};

/// 探测窗口的半高。流式加载的垂直半径至少 1 个区块，窗口落在已载入的范围内。
const HALF: i32 = 15;
/// 起始探测高度：海平面附近。
const START_Y: i32 = 62;
/// 探测高度的上下界。
const Y_MIN: i32 = -48;
const Y_MAX: i32 = 400;
/// 最多试几列、每列最多垂直移动几次、最多等多少帧。
const COLUMNS: u32 = 24;
const HOPS: u32 = 16;
const WAIT_FRAMES: u32 = 2400;
/// 列间距，格。
const STEP: i32 = 5;

/// 进行中的落点搜索。
#[derive(Clone, Debug)]
pub(crate) struct Search {
    column: u32,
    probe_y: i32,
    hops: u32,
    waited: u32,
}

/// 方形螺旋的第 `k` 个格偏移，`k = 0` 是原点。
fn spiral(k: u32) -> (i32, i32) {
    let (mut x, mut y, mut dx, mut dy) = (0i32, 0i32, 0i32, -1i32);
    for _ in 0..k {
        if x == y || (x < 0 && x == -y) || (x > 0 && x == 1 - y) {
            (dx, dy) = (-dy, dx);
        }
        x += dx;
        y += dy;
    }
    (x, y)
}

enum Probe {
    /// 窗口里还有区块没载入。
    Loading,
    Stand(i32),
    /// 窗口顶是实心：地面在更高处。
    Up,
    /// 窗口里没有可站的地面。
    Down,
}

impl VoxelGame {
    /// 开始搜索：玩家先停在起点列的起始高度，之后每帧由 [`Self::settle_landing`] 推进。
    pub(crate) fn begin_landing(&mut self) {
        self.dims.travel.search = Some(Search {
            column: 0,
            probe_y: START_Y,
            hops: 0,
            waited: 0,
        });
        self.player.teleport(Vec3::new(0.5, START_Y as f32, 0.5));
    }

    fn column_of(s: &Search) -> (i32, i32) {
        let (x, z) = spiral(s.column);
        (x * STEP, z * STEP)
    }

    fn free_cell(&self, x: i32, y: i32, z: i32) -> Option<bool> {
        let b = self.block(BlockPos::new(x, y, z))?;
        Some(!self.registry.is_solid(b) && !self.registry.is_liquid(b))
    }

    fn probe(&self, x: i32, z: i32, probe_y: i32) -> Probe {
        let (lo, hi) = (probe_y - HALF, probe_y + HALF);
        for y in lo..=hi {
            if self.block(BlockPos::new(x, y, z)).is_none() {
                return Probe::Loading;
            }
        }
        let solid_floor = |y: i32| {
            self.block(BlockPos::new(x, y, z))
                .is_some_and(|b| self.registry.is_solid(b) && !self.registry.is_liquid(b))
        };
        if self
            .block(BlockPos::new(x, hi, z))
            .is_some_and(|b| self.registry.is_solid(b))
        {
            return Probe::Up;
        }
        for y in (lo + 1..hi).rev() {
            let free = |dy| self.free_cell(x, y + dy, z) == Some(true);
            if solid_floor(y - 1) && free(0) && free(1) {
                return Probe::Stand(y);
            }
        }
        Probe::Down
    }

    /// 每帧开头推进落点搜索。没有搜索时什么也不做。
    pub(crate) fn settle_landing(&mut self) {
        let Some(mut s) = self.dims.travel.search.clone() else {
            return;
        };
        let (cx, cz) = Self::column_of(&s);
        self.player.teleport(Vec3::new(
            cx as f32 + 0.5,
            s.probe_y as f32,
            cz as f32 + 0.5,
        ));
        let next = match self.probe(cx, cz, s.probe_y) {
            Probe::Loading => {
                s.waited += 1;
                if s.waited > WAIT_FRAMES {
                    return self.give_up_landing();
                }
                self.dims.travel.search = Some(s);
                return;
            }
            Probe::Stand(y) => {
                self.dims.travel.search = None;
                return self.teleport(Vec3::new(cx as f32 + 0.5, y as f32, cz as f32 + 0.5));
            }
            Probe::Up => s.probe_y + 2 * HALF - 2,
            Probe::Down => s.probe_y - (2 * HALF - 2),
        };
        s.hops += 1;
        s.waited = 0;
        if s.hops > HOPS || !(Y_MIN..=Y_MAX).contains(&next) {
            s.column += 1;
            s.hops = 0;
            s.probe_y = START_Y;
        } else {
            s.probe_y = next;
        }
        if s.column >= COLUMNS {
            return self.give_up_landing();
        }
        self.dims.travel.search = Some(s);
    }

    /// 找不到安全地面：退回起点的普通传送，抬出方块的事交给 `settle_teleport`。
    fn give_up_landing(&mut self) {
        self.dims.travel.search = None;
        self.teleport(Vec3::new(0.5, START_Y as f32, 0.5));
    }
}

#[cfg(test)]
mod tests {
    use super::spiral;
    use std::collections::HashSet;

    #[test]
    fn spiral_visits_distinct_cells_starting_at_the_origin() {
        assert_eq!(spiral(0), (0, 0));
        let cells: HashSet<_> = (0..24).map(spiral).collect();
        assert_eq!(cells.len(), 24);
    }
}
