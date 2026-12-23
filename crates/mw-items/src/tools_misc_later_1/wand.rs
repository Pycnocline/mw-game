//! 延展杖：木/铜/钢三档一次最多放 9 / 25 / 64 块，沿点击面所在平面四向相连、同种方块；
//! 消耗手中方块，不耗耐久。支持轴向锁定与流体模式。

use mw_coord::coord;
use std::collections::{BTreeSet, VecDeque};

use super::Pos;

/// 木延展杖一次最多放置的块数。
pub const WAND_WOOD_LIMIT: u32 = 9;
/// 铜延展杖一次最多放置的块数。
pub const WAND_COPPER_LIMIT: u32 = 25;
/// 钢延展杖一次最多放置的块数。
pub const WAND_STEEL_LIMIT: u32 = 64;

/// 坐标轴。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Axis {
    /// 东西方向。
    X,
    /// 竖直方向。
    Y,
    /// 南北方向。
    Z,
}

/// 轴向锁定：限制延展时在平面内能走的方向。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AxisLock {
    /// 不锁定。
    #[default]
    None,
    /// 只沿南北（Z）。
    NorthSouth,
    /// 只沿东西（X）。
    EastWest,
    /// 只在水平面（X 与 Z）。
    Horizontal,
    /// 只沿竖直（Y）。
    Vertical,
}

impl AxisLock {
    /// 该锁定是否允许沿某轴延展。
    pub fn allows(self, axis: Axis) -> bool {
        match self {
            AxisLock::None => true,
            AxisLock::NorthSouth => axis == Axis::Z,
            AxisLock::EastWest => axis == Axis::X,
            AxisLock::Horizontal => axis != Axis::Y,
            AxisLock::Vertical => axis == Axis::Y,
        }
    }
}

/// 流体模式。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FluidMode {
    /// 遇流体停止：流体格不放置也不穿过。
    #[default]
    Stop,
    /// 穿过流体：只放置在静止水面下方的水格。
    PassThrough,
}

/// 一格的世界状态，由调用方提供。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cell {
    /// 空气，可放置。
    Air,
    /// 实心方块，参数为方块种类编号。
    Block(u32),
    /// 流体：`still` 为静止，`under_surface` 为位于水面下方。
    Fluid {
        /// 是否静止（非流动）。
        still: bool,
        /// 是否在水面下方（上方仍有同种流体）。
        under_surface: bool,
    },
}

fn placeable(cell: Cell, mode: FluidMode) -> bool {
    match cell {
        Cell::Air => true,
        Cell::Block(_) => false,
        Cell::Fluid {
            still,
            under_surface,
        } => mode == FluidMode::PassThrough && still && under_surface,
    }
}

fn step(p: Pos, axis: Axis, d: i32) -> Pos {
    match axis {
        Axis::X => (p.0 + coord(d), p.1, p.2),
        Axis::Y => (p.0, p.1 + coord(d), p.2),
        Axis::Z => (p.0, p.1, p.2 + coord(d)),
    }
}

/// 计算一次延展要放置的位置，按广度优先、方向顺序 X、Y、Z 的正负向固定，结果可复现。
///
/// `start` 是点击面前方的格，`normal` 是点击面法线所在轴（`sign` 为 `1` 或 `-1`，指向 `start` 一侧）；
/// 只有“背面”（`p` 沿法线反向一格）与起点背面是同种方块、且 `p` 本身可放置的格才会被选中。
/// 返回的位置数不超过 `limit`。背面不是方块时返回空。
pub fn wand_plan(
    limit: u32,
    start: Pos,
    normal: Axis,
    sign: i32,
    lock: AxisLock,
    mode: FluidMode,
    world: &dyn Fn(Pos) -> Cell,
) -> Vec<Pos> {
    let back = |p: Pos| world(step(p, normal, -sign));
    let Cell::Block(kind) = back(start) else {
        return Vec::new();
    };
    let ok = |p: Pos| back(p) == Cell::Block(kind) && placeable(world(p), mode);
    let mut out = Vec::new();
    if limit == 0 || !ok(start) {
        return out;
    }
    let mut seen = BTreeSet::from([start]);
    let mut queue = VecDeque::from([start]);
    while let Some(p) = queue.pop_front() {
        out.push(p);
        if out.len() as u32 >= limit {
            break;
        }
        for axis in [Axis::X, Axis::Y, Axis::Z] {
            if axis == normal || !lock.allows(axis) {
                continue;
            }
            for d in [1, -1] {
                let q = step(p, axis, d);
                if seen.insert(q) && ok(q) {
                    queue.push_back(q);
                }
            }
        }
    }
    out
}

/// 实际放置数：不超过杖的数量上限、手中方块数与可放置位置数。
pub fn wand_place_count(limit: u32, held: u32, available: u32) -> u32 {
    limit.min(held).min(available)
}
