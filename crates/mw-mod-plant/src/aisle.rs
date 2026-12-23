//! 厂内过道：哪些地面走得过机器人，从口到设备怎么走。
//!
//! 地面指每一列内部最低的一格；它和上面一格都空着才走得过。口贴着地面、设备也有一侧挨着过道时，
//! 货由地面机器人送；其余仍走顶棚下的搬运车。路线只由厂房形状和里面摆的方块决定。

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use mw_enclosure::Interior;
use mw_world::{coord, BlockPos, Coord};

/// 四个走向；平局时靠前的优先，路线因此唯一。
const SIDES: [[i32; 2]; 4] = [[1, 0], [-1, 0], [0, 1], [0, -1]];
/// 一条路线最多几个转折点（连起点终点）；更绕的改走顶棚。
pub(crate) const MAX_STOPS: usize = 16;
/// 最多探这么多列（暂定，约两百格见方）；更远的设备改走顶棚。
const MAX_COLUMNS: usize = 40_000;

/// 一间厂房的过道。
#[derive(Default)]
pub(crate) struct Aisles {
    /// 贴地两格里被方块占住的。
    blocked: BTreeSet<BlockPos>,
    /// 各口探出的地图：每一列从哪个方向走来。过道变了就清空，用到再探。
    fields: BTreeMap<BlockPos, Option<Field>>,
}

/// 从一个口探出去的结果。
struct Field {
    level: Coord,
    start: (Coord, Coord),
    /// 厂房占地的西北角与东西向列数，`from` 按行铺开。
    corner: (Coord, Coord),
    width: Coord,
    /// 每一列是朝哪个走向走到的（[`SIDES`] 的下标），或 [`FRESH`]、[`SHUT`]。
    from: Vec<u8>,
}

/// 还没看过的列。
const FRESH: u8 = 4;
/// 看过、走不过去的列。
const SHUT: u8 = 5;

impl Field {
    fn slot(&self, (x, z): (Coord, Coord)) -> Option<usize> {
        let (dx, dz) = (x - self.corner.0, z - self.corner.1);
        if !(0..self.width).contains(&dx) || dz < 0 {
            return None;
        }
        let at = dz as usize * self.width as usize + dx as usize;
        (at < self.from.len()).then_some(at)
    }
}

/// 该格是否贴着这一列的地面。
pub(crate) fn low(interior: &Interior, pos: BlockPos) -> bool {
    let runs = interior.column(pos.x, pos.z);
    runs.iter()
        .any(|&(lo, hi)| (lo..=hi.min(lo + 1)).contains(&pos.y))
}

impl Aisles {
    /// 换成从头清点到的一份。
    pub fn reset(&mut self, blocked: BTreeSet<BlockPos>) {
        self.blocked = blocked;
        self.fields.clear();
    }

    /// 贴地的一格放了或拆了方块。
    pub fn set(&mut self, pos: BlockPos, full: bool) {
        let changed = match full {
            true => self.blocked.insert(pos),
            false => self.blocked.remove(&pos),
        };
        if changed {
            self.fields.clear();
        }
    }

    /// 这一格现在算不算占住；没载入的格沿用它。
    pub fn holds(&self, pos: BlockPos) -> bool {
        self.blocked.contains(&pos)
    }

    /// 过道的形状变了但占住的格没变（墙动过）。
    pub fn forget(&mut self) {
        self.fields.clear();
    }

    fn walkable(&self, interior: &Interior, (x, z): (Coord, Coord), level: Coord) -> bool {
        let mut runs = interior.column(x, z).iter();
        let fits = runs.any(|&(lo, hi)| lo == level && hi > lo);
        let clear = |y| !self.blocked.contains(&BlockPos::new(x, y, z));
        fits && clear(level) && clear(level + 1)
    }

    fn explore(&self, interior: &Interior, port: BlockPos) -> Option<Field> {
        let ground = |(x, z)| {
            let mut runs = interior.column(x, z).iter();
            let run = runs.find(|&&(lo, hi)| (lo..=hi.min(lo + 1)).contains(&port.y));
            run.map(|&(lo, _)| lo)
        };
        let beside = SIDES.map(|[dx, dz]| (port.x + coord(dx), port.z + coord(dz)));
        let (start, level) = beside.into_iter().find_map(|at| {
            let level = ground(at)?;
            self.walkable(interior, at, level).then_some((at, level))
        })?;
        let (min, max) = interior.bounds()?;
        let width = max.x - min.x + 1;
        let mut field = Field {
            level,
            start,
            corner: (min.x, min.z),
            width,
            from: vec![FRESH; width as usize * (max.z - min.z + 1) as usize],
        };
        let slot = field.slot(start)?;
        field.from[slot] = 0;
        let mut queue = VecDeque::from([start]);
        let mut seen = 1;
        while let Some((x, z)) = queue.pop_front() {
            for (side, [dx, dz]) in SIDES.into_iter().enumerate() {
                let next = (x + coord(dx), z + coord(dz));
                let Some(slot) = field.slot(next).filter(|&s| field.from[s] == FRESH) else {
                    continue;
                };
                if seen < MAX_COLUMNS && self.walkable(interior, next, level) {
                    field.from[slot] = side as u8;
                    seen += 1;
                    queue.push_back(next);
                } else {
                    field.from[slot] = SHUT;
                }
            }
        }
        Some(field)
    }

    /// 从口走到设备旁边的转折点（含两头）和一共几步；没有路时为 `None`。
    pub fn route(
        &mut self,
        interior: &Interior,
        port: BlockPos,
        device: BlockPos,
    ) -> Option<(Vec<BlockPos>, u64)> {
        if !self.fields.contains_key(&port) {
            let field = self.explore(interior, port);
            self.fields.insert(port, field);
        }
        let field = self.fields.get(&port)?.as_ref()?;
        if !(field.level..=field.level + 1).contains(&device.y) {
            return None;
        }
        let paths = SIDES.map(|[dx, dz]| field.back((device.x + coord(dx), device.z + coord(dz))));
        let path = paths.into_iter().flatten().min_by_key(Vec::len)?;
        let steps = path.len() as u64 - 1;
        let mut stops: Vec<(Coord, Coord)> = Vec::new();
        for at in path.into_iter().rev() {
            if let [.., a, b] = stops[..] {
                let straight = (a.0 == b.0 && b.0 == at.0) || (a.1 == b.1 && b.1 == at.1);
                if straight {
                    stops.pop();
                }
            }
            stops.push(at);
        }
        let on = |(x, z)| BlockPos::new(x, field.level, z);
        (stops.len() <= MAX_STOPS).then(|| (stops.into_iter().map(on).collect(), steps))
    }
}

impl Field {
    /// 从 `at` 一路退回起点；没探到为 `None`。
    fn back(&self, mut at: (Coord, Coord)) -> Option<Vec<(Coord, Coord)>> {
        let mut path = vec![at];
        while at != self.start {
            let [dx, dz] = *SIDES.get(usize::from(self.from[self.slot(at)?]))?;
            at = (at.0 - coord(dx), at.1 - coord(dz));
            path.push(at);
        }
        Some(path)
    }
}
