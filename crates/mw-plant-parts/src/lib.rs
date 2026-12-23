//! 组件拼成的设备：几种独立方块挨着放就算一组，没有哪一块代表整台。
//!
//! 干活的是工位，摆几个就有几倍产量；控制柜、配电柜、上下料台、加热炉、冷凝器、泵组是配套，各厂共用；
//! 工序段也是配套，只给一种机器用。每台配套最多带
//! [`STATIONS_PER_MODULE`] 个工位。配套不够时，按坐标排在后面的工位停着，并记下缺哪样。
//! 不用配套的整机不进组，挨着柜子也各算各的。两组挨在一起就并成一组，配套合起来算。
//! 挨着是指占的长方体有一面相贴，只碰到棱或角不算。
//!
//! 厂房（`mw-mod-plant`）和不进厂房的大机器共用这一份规则。这里只回答哪些件成一组、
//! 缺哪种柜子、能带几个工位；配方、电力、存档和方块名称都由调用方管。
#![warn(missing_docs)]
#![forbid(unsafe_code)]

use mw_world::{BlockId, BlockPos, BlockRegistry, Coord};
use std::collections::{BTreeMap, BTreeSet};

use mw_world::body::cells_of;

/// 一台配套最多带几个工位（暂定）。
pub const STATIONS_PER_MODULE: usize = 4;

/// 找邻居时归堆用的大格边长。
const PILE: Coord = 16;

/// 配套组件的种类。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Module {
    /// 控制柜。
    Control,
    /// 配电柜。
    Power,
    /// 上下料台。
    Loader,
    /// 加热炉。
    Furnace,
    /// 冷凝器。
    Cooler,
    /// 泵组。
    Pump,
    /// 某种机器自己的一段工序，例如铸造线的冷却隧道；值是调用方给的名字，这里不解释。
    Stage(&'static str),
}

/// 组件占的长方体，相对主格，两头都含；单格方块就是全零。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Span {
    /// 最小一角。
    pub min: [Coord; 3],
    /// 最大一角。
    pub max: [Coord; 3],
}

impl Span {
    /// 方块占多大；单格方块就是一格。
    pub fn of(blocks: &dyn BlockRegistry, block: BlockId) -> Self {
        let grow = |s: Self, p: BlockPos| Self {
            min: [s.min[0].min(p.x), s.min[1].min(p.y), s.min[2].min(p.z)],
            max: [s.max[0].max(p.x), s.max[1].max(p.y), s.max[2].max(p.z)],
        };
        cells_of(blocks, BlockPos::new(0, 0, 0), block).fold(Self::default(), grow)
    }

    fn at(self, p: BlockPos) -> Self {
        let home = [p.x, p.y, p.z];
        Self {
            min: [0, 1, 2].map(|i| home[i] + self.min[i]),
            max: [0, 1, 2].map(|i| home[i] + self.max[i]),
        }
    }

    /// 连同外面一圈，碰到哪些边长 [`PILE`] 的大格。
    fn cells(&self) -> impl Iterator<Item = [Coord; 3]> {
        let low = self.min.map(|v| (v - 1).div_euclid(PILE));
        let high = self.max.map(|v| (v + 1).div_euclid(PILE));
        let [xs, ys, zs] = [0, 1, 2].map(|i| low[i]..=high[i]);
        xs.flat_map(move |x| {
            let zs = zs.clone();
            ys.clone()
                .flat_map(move |y| zs.clone().map(move |z| [x, y, z]))
        })
    }

    /// 有一面相贴。
    fn touches(&self, other: &Self) -> bool {
        // 每个方向上隔开几格：负数和零是重叠，1 是正好挨着。
        let gaps = [0, 1, 2].map(|i| (self.min[i] - other.max[i]).max(other.min[i] - self.max[i]));
        gaps.iter().all(|&g| g <= 1) && gaps.iter().filter(|&&g| g == 1).count() == 1
    }
}

/// 一个组件在组里做什么。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role<'a> {
    /// 工位。
    Station {
        /// 调用方自己的编号，原样带回，这里不解释。
        tag: usize,
        /// 要哪些配套才开工；空着就是不进组的整机。
        needs: &'a [Module],
    },
    /// 配套。
    Module(Module),
}

/// 一个组件：占多大、做什么。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Piece<'a> {
    /// 占的长方体，相对主格。
    pub span: Span,
    /// 做什么。
    pub role: Role<'a>,
}

/// 一组挨着的组件。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Rig {
    /// 工位与它的编号，按坐标升序。
    pub stations: BTreeMap<BlockPos, usize>,
    /// 配套。
    pub modules: BTreeMap<BlockPos, Module>,
    /// 关着的控制柜，不带工位。
    pub off: BTreeSet<BlockPos>,
    /// 停着的工位各缺什么。
    pub lacking: BTreeMap<BlockPos, BTreeSet<Module>>,
}

/// 一处地方的全部组。
#[derive(Clone, Debug, Default)]
pub struct Rigs {
    groups: Vec<Rig>,
    owner: BTreeMap<BlockPos, usize>,
}

impl Rigs {
    /// 把这些组件分组，并给每个工位配上配套；`off` 是关着的控制柜。同一位置只能给一件。
    pub fn assemble<'a>(
        pieces: impl IntoIterator<Item = (BlockPos, Piece<'a>)>,
        off: &BTreeSet<BlockPos>,
    ) -> Self {
        let whole = |role: Role<'_>| matches!(role, Role::Station { needs: [], .. });
        let mut boxes: Vec<_> = pieces
            .into_iter()
            .map(|(p, piece)| (piece.span.at(p), p, whole(piece.role), piece.role))
            .collect();
        boxes.sort_unstable_by_key(|(s, p, ..)| (s.min[0], *p));
        let mut root: Vec<usize> = (0..boxes.len()).collect();
        // 按大格归堆，只和同一堆里的比；整机不进组，不用比。
        let mut near: BTreeMap<[Coord; 3], Vec<usize>> = BTreeMap::new();
        for (i, (span, ..)) in boxes.iter().enumerate().filter(|(_, b)| !b.2) {
            for cell in span.cells() {
                near.entry(cell).or_default().push(i);
            }
        }
        for pile in near.values() {
            for (n, &i) in pile.iter().enumerate() {
                for &j in &pile[n + 1..] {
                    if boxes[i].0.touches(&boxes[j].0) {
                        let (a, b) = (find(&mut root, i), find(&mut root, j));
                        root[a.max(b)] = a.min(b);
                    }
                }
            }
        }
        let mut out = Self::default();
        let mut slot = BTreeMap::new();
        let mut needs = BTreeMap::new();
        for (i, &(_, pos, _, role)) in boxes.iter().enumerate() {
            let group = *slot.entry(find(&mut root, i)).or_insert_with(|| {
                out.groups.push(Rig::default());
                out.groups.len() - 1
            });
            let rig = &mut out.groups[group];
            match role {
                Role::Station { tag, needs: own } => {
                    rig.stations.insert(pos, tag);
                    needs.insert(pos, own);
                }
                Role::Module(kind) => drop(rig.modules.insert(pos, kind)),
            }
            if off.contains(&pos) {
                rig.off.insert(pos);
            }
            out.owner.insert(pos, group);
        }
        for rig in &mut out.groups {
            rig.supply(&needs);
        }
        out
    }

    /// 能干活的工位与编号。
    pub fn ready(&self) -> BTreeMap<BlockPos, usize> {
        let all = self.groups.iter().flat_map(|r| {
            let ready = r
                .stations
                .iter()
                .filter(|(p, _)| !r.lacking.contains_key(p));
            ready.map(|(&p, &i)| (p, i))
        });
        all.collect()
    }

    /// `pos` 这个组件所在的组。
    pub fn of(&self, pos: BlockPos) -> Option<&Rig> {
        self.groups.get(*self.owner.get(&pos)?)
    }

    /// 有没有工位因为控制柜关着而停。
    pub fn switched_off(&self) -> bool {
        let waits = |r: &Rig| r.lacking.values().any(|m| m.contains(&Module::Control));
        self.groups.iter().any(|r| !r.off.is_empty() && waits(r))
    }

    /// 停着的工位缺的配套，各组合在一起。
    pub fn lacking(&self) -> BTreeSet<Module> {
        let all = self.groups.iter().flat_map(|r| r.lacking.values());
        all.flatten().copied().collect()
    }
}

impl Rig {
    fn supply(&mut self, needs: &BTreeMap<BlockPos, &[Module]>) {
        let mut left: BTreeMap<Module, usize> = BTreeMap::new();
        for (_, &kind) in self.modules.iter().filter(|(p, _)| !self.off.contains(p)) {
            *left.entry(kind).or_default() += STATIONS_PER_MODULE;
        }
        for &pos in self.stations.keys() {
            let needs = needs.get(&pos).copied().unwrap_or_default();
            let out = |m: &&Module| left.get(m).is_none_or(|&n| n == 0);
            let short: BTreeSet<_> = needs.iter().filter(out).copied().collect();
            if !short.is_empty() {
                self.lacking.insert(pos, short);
                continue;
            }
            for m in needs {
                left.entry(*m).and_modify(|n| *n -= 1);
            }
        }
    }
}

fn find(root: &mut [usize], mut i: usize) -> usize {
    while root[i] != i {
        root[i] = root[root[i]];
        i = root[i];
    }
    i
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cube(at: [Coord; 3], size: Coord) -> Span {
        Span {
            min: at,
            max: at.map(|v| v + size - 1),
        }
    }

    #[test]
    fn only_a_shared_face_joins() {
        let a = cube([0, 0, 0], 3);
        assert!(a.touches(&cube([3, 1, 2], 3)));
        assert!(cube([3, 1, 2], 3).touches(&a));
        assert!(!a.touches(&cube([4, 0, 0], 3)), "隔一格");
        assert!(!a.touches(&cube([3, 3, 0], 3)), "只碰到棱");
        assert!(!a.touches(&cube([3, 3, 3], 3)), "只碰到角");
    }
}
