//! 延展杖的编辑辅助：撤销（联机只撤销自己的放置）与对称模式（不改变数量上限）。

use super::wand::Axis;
use super::Pos;
use mw_coord::Coord;

/// 一次放置记录。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Placement {
    /// 放置者编号。
    pub owner: u64,
    /// 放置的位置。
    pub cells: Vec<Pos>,
}

/// 撤销结果：被撤销的位置与返还的材料块数（等于位置数）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Undone {
    /// 被撤销的位置。
    pub cells: Vec<Pos>,
    /// 返还的材料块数。
    pub refund: u32,
}

/// 放置历史，按时间先后保存。
#[derive(Clone, Debug, Default)]
pub struct WandHistory {
    log: Vec<Placement>,
}

impl WandHistory {
    /// 空历史。
    pub fn new() -> Self {
        Self::default()
    }

    /// 记录一次放置；空放置不记。
    pub fn record(&mut self, owner: u64, cells: Vec<Pos>) {
        if !cells.is_empty() {
            self.log.push(Placement { owner, cells });
        }
    }

    /// 撤销 `owner` 最近的一次放置并返还材料；别人的放置不受影响，没有可撤销的返回 `None`。
    pub fn undo(&mut self, owner: u64) -> Option<Undone> {
        let i = self.log.iter().rposition(|p| p.owner == owner)?;
        let p = self.log.remove(i);
        Some(Undone {
            refund: p.cells.len() as u32,
            cells: p.cells,
        })
    }
}

/// 镜像一个位置：沿 `axis` 轴相对镜像面（坐标为 `plane`）取对称，`c → 2 * plane - c`。
pub fn mirror_pos(p: Pos, axis: Axis, plane: Coord) -> Pos {
    let flip = |c: Coord| 2 * plane - c;
    match axis {
        Axis::X => (flip(p.0), p.1, p.2),
        Axis::Y => (p.0, flip(p.1), p.2),
        Axis::Z => (p.0, p.1, flip(p.2)),
    }
}

/// 对称放置：每个位置后紧跟它的镜像（已在列表中的不重复），总数不超过 `limit`，数量上限不变。
pub fn mirrored_plan(cells: &[Pos], axis: Axis, plane: Coord, limit: u32) -> Vec<Pos> {
    let mut out: Vec<Pos> = Vec::new();
    for &c in cells {
        for p in [c, mirror_pos(c, axis, plane)] {
            if out.len() as u32 >= limit {
                return out;
            }
            if !out.contains(&p) {
                out.push(p);
            }
        }
    }
    out
}
