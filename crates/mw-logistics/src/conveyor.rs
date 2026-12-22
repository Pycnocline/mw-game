//! 传送带与机械臂的搬运规则，纯整数、只看游戏时间。
//!
//! 一格传送带有前后两个位子，每个周期每件货前进一个位子，到头进下一条带或交给
//! 前方的存储；进不去就停在原处。机械臂从身后取一件，下个周期放到身前。两者只有
//! 被传动带到时才动。箱子、机器等由调用方经 [`Ports`] 提供，本模块不读世界。

use mw_world::BlockPos;
use std::collections::{BTreeMap, BTreeSet, VecDeque};

/// 两次搬运之间的游戏毫秒数。
pub const PERIOD_MS: u64 = 400;
/// 转动沿传送带最多传多少格（待平衡）。
pub const BELT_REACH: u32 = 32;

/// 传送带两端和机械臂两头接的存储。一次只交接一件。
pub trait Ports {
    /// 把一件 `item` 从 `from` 交给 `to`，收下返回真。
    fn give(&mut self, to: BlockPos, from: BlockPos, item: u32) -> bool;
    /// 从 `from` 取一件给 `to`，没有可取的返回 `None`。
    fn take(&mut self, from: BlockPos, to: BlockPos) -> Option<u32>;
}

/// 一格传送带或一台机械臂。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cell {
    /// 是机械臂。
    pub arm: bool,
    /// 是采石机：当机械臂用，但不从身后取，货由 [`crate::quarry`] 挖来。
    pub digs: bool,
    /// 采石机下一个要看的格子。
    pub dug: u32,
    /// 货的去向，水平单位向量。
    pub dir: [i32; 3],
    /// 传送带：后、前两个位子。机械臂只用第一个。
    pub slots: [Option<u32>; 2],
}

impl Cell {
    /// 一格空的传送带或机械臂。
    pub fn new(arm: bool, dir: [i32; 3]) -> Self {
        Self {
            arm,
            digs: false,
            dug: 0,
            dir,
            slots: [None; 2],
        }
    }

    /// 货的去处。
    pub fn front(&self, pos: BlockPos) -> BlockPos {
        pos.offset(self.dir)
    }

    /// 机械臂取货处。
    pub fn back(&self, pos: BlockPos) -> BlockPos {
        pos.offset(self.dir.map(|d| -d))
    }
}

/// 全部传送带与机械臂，按坐标排序，结果与放置先后无关。
pub type Cells = BTreeMap<BlockPos, Cell>;

/// `from` 这条带能不能把货推进 `to`：不是迎面对着的另一条带。
fn feeds(cells: &Cells, from: BlockPos) -> Option<BlockPos> {
    let cell = cells.get(&from)?;
    let to = cell.front(from);
    let next = cells.get(&to)?;
    (!cell.arm && !next.arm && next.front(to) != from).then_some(to)
}

/// 被带动的格子。`direct` 是传动轴、齿轮箱或动力源直接碰到的格子；转动再沿首尾
/// 相接的传送带往两头传 [`BELT_REACH`] 格，机械臂挨着在转的传送带（取货或放货
/// 那头）也能动。
pub fn turned(cells: &Cells, direct: &BTreeSet<BlockPos>) -> BTreeSet<BlockPos> {
    let mut feeders: BTreeMap<BlockPos, Vec<BlockPos>> = BTreeMap::new();
    for &pos in cells.keys() {
        if let Some(to) = feeds(cells, pos) {
            feeders.entry(to).or_default().push(pos);
        }
    }
    let mut out: BTreeSet<BlockPos> = direct
        .iter()
        .filter(|p| cells.contains_key(p))
        .copied()
        .collect();
    let mut frontier: VecDeque<(BlockPos, u32)> = out
        .iter()
        .filter(|p| !cells[p].arm)
        .map(|&p| (p, 0))
        .collect();
    while let Some((pos, depth)) = frontier.pop_front() {
        if depth >= BELT_REACH {
            continue;
        }
        let next = feeds(cells, pos);
        for n in next
            .into_iter()
            .chain(feeders.get(&pos).into_iter().flatten().copied())
        {
            if out.insert(n) {
                frontier.push_back((n, depth + 1));
            }
        }
    }
    let belt = |p: BlockPos| cells.get(&p).is_some_and(|c| !c.arm) && out.contains(&p);
    let arms: Vec<BlockPos> = cells
        .iter()
        .filter(|(&p, c)| c.arm && (belt(c.front(p)) || belt(c.back(p))))
        .map(|(&p, _)| p)
        .collect();
    out.extend(arms);
    out
}

/// 在转的传送带，下游在前：同一周期里前面腾出的位子后面立刻能补上。
fn downstream_first(cells: &Cells, moving: &BTreeSet<BlockPos>) -> Vec<BlockPos> {
    let mut depth: BTreeMap<BlockPos, usize> = BTreeMap::new();
    for &start in moving
        .iter()
        .filter(|p| cells.get(p).is_some_and(|c| !c.arm))
    {
        let mut path = Vec::new();
        let mut seen = BTreeSet::new();
        let mut at = Some(start);
        while let Some(p) = at.filter(|p| !depth.contains_key(p) && seen.insert(*p)) {
            path.push(p);
            at = feeds(cells, p);
        }
        let first = at.and_then(|p| depth.get(&p)).map_or(0, |d| d + 1);
        for (d, p) in (first..).zip(path.into_iter().rev()) {
            depth.insert(p, d);
        }
    }
    let mut order: Vec<(usize, BlockPos)> = moving
        .iter()
        .filter(|p| cells.get(p).is_some_and(|c| !c.arm))
        .map(|p| (depth[p], *p))
        .collect();
    order.sort_unstable();
    order.into_iter().map(|(_, p)| p).collect()
}

/// 把 `item` 交到 `to`：传送带收进后面的位子，其余交给存储。
fn hand(cells: &mut Cells, ports: &mut dyn Ports, from: BlockPos, to: BlockPos, item: u32) -> bool {
    match cells.get_mut(&to) {
        Some(next) if next.arm => false,
        Some(next) => {
            let head_on = next.front(to) == from;
            let free = !head_on && next.slots[0].is_none();
            if free {
                next.slots[0] = Some(item);
            }
            free
        }
        None => ports.give(to, from, item),
    }
}

/// 让 `moving` 里的格子走一个周期。传送带先走（下游在前），机械臂后走；本周期刚到
/// 的货下个周期才能再动。
pub fn step(cells: &mut Cells, moving: &BTreeSet<BlockPos>, ports: &mut dyn Ports) {
    let mut fresh: BTreeSet<(BlockPos, usize)> = BTreeSet::new();
    for pos in downstream_first(cells, moving) {
        let cell = cells[&pos];
        let to = cell.front(pos);
        if let Some(item) = cell.slots[1].filter(|_| !fresh.contains(&(pos, 1))) {
            if hand(cells, ports, pos, to, item) {
                cells.get_mut(&pos).expect("本格").slots[1] = None;
                fresh.insert((to, 0));
            }
        }
        let cell = cells.get_mut(&pos).expect("本格");
        if cell.slots[1].is_none() && !fresh.contains(&(pos, 0)) {
            cell.slots[1] = cell.slots[0].take();
            fresh.insert((pos, 1));
        }
    }
    for &pos in moving {
        let Some(cell) = cells.get(&pos).copied().filter(|c| c.arm) else {
            continue;
        };
        let (from, to) = (cell.back(pos), cell.front(pos));
        let mut held = cell.slots[0];
        if let Some(item) = held {
            if hand(cells, ports, pos, to, item) {
                held = None;
                fresh.insert((to, 0));
            }
        }
        if held.is_none() && !cell.digs {
            held = match cells.get_mut(&from) {
                Some(belt) if !belt.arm => (0..2)
                    .rev()
                    .find(|&i| belt.slots[i].is_some() && !fresh.contains(&(from, i)))
                    .and_then(|i| belt.slots[i].take()),
                Some(_) => None,
                None => ports.take(from, pos),
            };
        }
        cells.get_mut(&pos).expect("本格").slots[0] = held;
    }
}
