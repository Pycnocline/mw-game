//! 爆炸缺口灌水：流动规则只向外铺几格，挨着海、湖的大坑靠这里补满。
//!
//! 从缺口里挨着大水体的格子起，沿相通的空位和流动水填成源，低处优先，不高过水面。
//! 只由 [`PhysicsState::flood_after_blast`](crate::PhysicsState::flood_after_blast) 触发，
//! 平常挖放方块仍按流动规则走。结果只看游戏时间与输入。

use crate::cells::{arr, bp, Cells, Pos};
use crate::{FLOOD_BUDGET, FLOOD_DELAY_STEPS};
use mw_runtime::{Reader, Writer};
use mw_world::fluid::replaceable;
use mw_world::{coord, BlockId, BlockPos, BlockRegistry, Coord, FluidInfo};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

/// 相连的源达到这么多格才算大水体；桶里倒出的水池到不了。
pub(crate) const RESERVOIR: usize = 1024;
/// 一批缺口至多灌这么多格。
const LIMIT: u32 = 4_000_000;

const SIDES_AND_UP: [[i32; 3]; 5] = [[1, 0, 0], [-1, 0, 0], [0, 0, 1], [0, 0, -1], [0, 1, 0]];
const ALL6: [[i32; 3]; 6] = [
    [1, 0, 0],
    [-1, 0, 0],
    [0, 1, 0],
    [0, -1, 0],
    [0, 0, 1],
    [0, 0, -1],
];

/// 待灌的格子，键为 `(y, x, z)`，低处先灌。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Flood {
    open: BTreeSet<(Coord, Coord, Coord)>,
    kind: u8,
    /// 水面高度，灌到这一层为止。
    top: Coord,
    left: u32,
    /// 从这个流体步起开始灌。
    start: u64,
}

fn key(p: BlockPos) -> (Coord, Coord, Coord) {
    (p.y, p.x, p.z)
}

/// 这一格能不能灌成 `kind` 的源：空位、植物一类可替换方块，或同类的流动水。
fn floodable(reg: &dyn BlockRegistry, block: BlockId, kind: u8) -> bool {
    match reg.fluid(block) {
        Some(f) => f.kind == kind && !f.is_source(),
        None => replaceable(reg, block),
    }
}

fn source_of(cells: &Cells, p: BlockPos) -> Option<u8> {
    let f = cells.reg().fluid(cells.block(p)?)?;
    let endless = cells.reg().fluid_kind(f.kind)?.infinite;
    (f.is_source() && endless).then_some(f.kind)
}

/// `from` 处的源所在水体够大时返回 `true`；查过的格子记进 `seen`，同一批不重复查。
fn is_reservoir(cells: &Cells, from: BlockPos, kind: u8, seen: &mut BTreeMap<Pos, bool>) -> bool {
    if let Some(&verdict) = seen.get(&arr(from)) {
        return verdict;
    }
    let mut found = BTreeSet::from([arr(from)]);
    let mut queue = VecDeque::from([from]);
    while let Some(p) = queue.pop_front() {
        if found.len() >= RESERVOIR {
            break;
        }
        for d in ALL6 {
            let n = p.offset(d);
            if source_of(cells, n) == Some(kind) && found.insert(arr(n)) {
                queue.push_back(n);
            }
        }
    }
    let big = found.len() >= RESERVOIR;
    seen.extend(found.into_iter().map(|p| (p, big)));
    big
}

impl Flood {
    pub(crate) fn len(&self) -> usize {
        self.open.len()
    }

    /// 下一次要灌的流体步；没有待灌的为 `None`。
    pub(crate) fn due(&self) -> Option<u64> {
        (!self.open.is_empty()).then_some(self.start)
    }

    pub(crate) fn retain(&mut self, keep: impl Fn(Pos) -> bool) {
        self.open.retain(|&(y, x, z)| keep([x, y, z]));
    }

    pub(crate) fn seed(&mut self, cells: &Cells, removed: &[Pos], ceiling: Coord, now: u64) {
        let reg = cells.reg();
        let mut seen = BTreeMap::new();
        let mut found = false;
        for &p in removed.iter().filter(|p| p[1] <= ceiling) {
            let at = bp(p);
            let Some(block) = cells.block(at) else {
                continue;
            };
            for d in SIDES_AND_UP {
                let water = at.offset(d);
                let Some(kind) = source_of(cells, water) else {
                    continue;
                };
                if !floodable(reg, block, kind) || (!self.open.is_empty() && kind != self.kind) {
                    continue;
                }
                // 这一批已经认出一处大水体后，不再到处搜：缺口彼此相通。
                let big = match seen.get(&arr(water)) {
                    Some(&verdict) => verdict,
                    None => !found && is_reservoir(cells, water, kind, &mut seen),
                };
                if !big {
                    continue;
                }
                let mut surface = water;
                while surface.y < ceiling && source_of(cells, surface.offset([0, 1, 0])).is_some() {
                    surface = surface.offset([0, 1, 0]);
                }
                if self.open.is_empty() {
                    (self.kind, self.top, self.left) = (kind, Coord::MIN, LIMIT);
                }
                self.top = self.top.max(surface.y.min(ceiling));
                found = true;
                if at.y <= self.top {
                    self.open.insert(key(at));
                }
            }
        }
        // 还在炸就一直往后推，等缺口成形再灌。
        if !self.open.is_empty() {
            self.start = now + FLOOD_DELAY_STEPS;
        }
    }

    /// 走一个流体步，仅处理 `active` 内的待灌格，返回其中挨着别类流体、还要按流动规则再查的格子。
    pub(crate) fn step_in(
        &mut self,
        cells: &mut Cells,
        now: u64,
        active: Option<&BTreeSet<Pos>>,
    ) -> Vec<BlockPos> {
        let mut contacts = Vec::new();
        if self.open.is_empty() || now < self.start {
            return contacts;
        }
        let reg = cells.reg();
        let Some(source) = reg.fluid_block(self.kind, FluidInfo::SOURCE) else {
            self.open.clear();
            return contacts;
        };
        let mut done = 0;
        let mut skipped = Vec::new();
        while done < FLOOD_BUDGET && self.left > 0 {
            let next = loop {
                let Some(entry @ (y, x, z)) = self.open.pop_first() else {
                    break None;
                };
                if active.is_none_or(|set| {
                    set.contains(&[x, y, z].map(|c| c.div_euclid(coord(mw_world::CHUNK_SIZE))))
                }) {
                    break Some(entry);
                }
                skipped.push(entry);
            };
            let Some((y, x, z)) = next else {
                break;
            };
            let p = BlockPos::new(x, y, z);
            if !cells.block(p).is_some_and(|b| floodable(reg, b, self.kind)) {
                continue;
            }
            cells.set(p, source);
            done += 1;
            self.left -= 1;
            let mut other = false;
            for d in ALL6 {
                let n = p.offset(d);
                let Some(b) = cells.block(n) else { continue };
                other |= reg.fluid(b).is_some_and(|f| f.kind != self.kind);
                if n.y <= self.top && floodable(reg, b, self.kind) {
                    self.open.insert(key(n));
                }
            }
            if other {
                contacts.push(p);
            }
        }
        self.open.extend(skipped);
        if self.left == 0 {
            self.open.clear();
        }
        contacts
    }

    /// 没有待灌的格子时什么都不写，旧存档照常读。
    pub(crate) fn encode(&self, w: &mut Writer) {
        if self.open.is_empty() {
            return;
        }
        w.u8(self.kind)
            .coord(self.top)
            .u32(self.left)
            .u64(self.start);
        w.u32(self.open.len() as u32);
        for &(y, x, z) in &self.open {
            w.coords([x, y, z]);
        }
    }

    pub(crate) fn decode_with_kind(kind: u8, r: &mut Reader) -> Result<Self, String> {
        let mut flood = Self {
            kind,
            top: r.coord()?,
            left: r.u32()?,
            start: r.u64()?,
            open: BTreeSet::new(),
        };
        let n = r.u32()?;
        let mut prev = None;
        for _ in 0..n {
            let p = bp(r.coords()?);
            if prev.is_some_and(|q| q >= key(p)) {
                return Err("待灌水格未严格升序".into());
            }
            prev = Some(key(p));
            flood.open.insert(key(p));
        }
        if flood.open.is_empty() {
            return Err("灌水段为空".into());
        }
        Ok(flood)
    }
}
