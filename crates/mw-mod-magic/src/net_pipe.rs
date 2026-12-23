//! 谐质管网与泵。管段按六向相邻连通，可装过滤白名单；泵从背后的谐罐抽、沿朝向推进管网，
//! 送进按广度优先最先够到、且装得下的谐罐。泵与每段管都是每秒至多 20 谐。

use crate::net_port::{add, sub, total};
use crate::net_tank::Tank;
use crate::store_codec::parse_kind;
use mw_magic::magic_essence_network_storage::Kind;
use mw_magic::magic_essence_network_storage_later::{Pump, PORT_PER_S};
use mw_runtime::coord;
use mw_runtime::BlockPos;
use std::collections::{BTreeMap, BTreeSet, VecDeque};

/// 泵的朝向。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dir {
    /// +x。
    East,
    /// -x。
    West,
    /// +y。
    Up,
    /// -y。
    Down,
    /// +z。
    South,
    /// -z。
    North,
}

impl Dir {
    /// 六向，广度优先也按这个顺序展开。
    pub const ALL: [Self; 6] = [
        Self::East,
        Self::West,
        Self::Up,
        Self::Down,
        Self::South,
        Self::North,
    ];

    /// 命令里的名字。
    pub fn key(self) -> &'static str {
        match self {
            Self::East => "+x",
            Self::West => "-x",
            Self::Up => "+y",
            Self::Down => "-y",
            Self::South => "+z",
            Self::North => "-z",
        }
    }

    fn step(self, p: BlockPos, sign: i32) -> BlockPos {
        let (x, y, z) = match self {
            Self::East => (1, 0, 0),
            Self::West => (-1, 0, 0),
            Self::Up => (0, 1, 0),
            Self::Down => (0, -1, 0),
            Self::South => (0, 0, 1),
            Self::North => (0, 0, -1),
        };
        BlockPos::new(
            p.x.saturating_add(coord(x * sign)),
            p.y.saturating_add(coord(y * sign)),
            p.z.saturating_add(coord(z * sign)),
        )
    }
}

/// 一段谐质管。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Pipe {
    /// 过滤器白名单；空表示没装过滤器，全部放行。
    pub(crate) allow: Vec<Kind>,
}

impl Pipe {
    fn passes(&self, k: Kind) -> bool {
        self.allow.is_empty() || self.allow.contains(&k)
    }
}

/// 一台沿管推送的泵。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PumpUnit {
    pub(crate) dir: Dir,
}

impl Default for PumpUnit {
    fn default() -> Self {
        Self { dir: Dir::East }
    }
}

impl Pipe {
    /// `set allow [谐质…]` 换上或摘掉过滤器。
    pub(crate) fn edit(&mut self, op: &str, args: &[&str]) -> Result<(), String> {
        let ("set", ["allow", list @ ..]) = (op, args) else {
            return Err("管段只有 set allow".into());
        };
        let mut v = Vec::new();
        for s in list {
            let k = parse_kind(s)?;
            if !v.contains(&k) {
                v.push(k);
            }
        }
        self.allow = v;
        Ok(())
    }
}

impl PumpUnit {
    /// `set dir ±x|±y|±z` 改朝向。
    pub(crate) fn edit(&mut self, op: &str, args: &[&str]) -> Result<(), String> {
        let ("set", ["dir", d]) = (op, args) else {
            return Err("泵只有 set dir".into());
        };
        self.dir = Dir::ALL
            .into_iter()
            .find(|x| x.key() == *d)
            .ok_or("朝向应为 +x -x +y -y +z -z")?;
        Ok(())
    }
}

/// 本秒管网：逐段记已经走过的量。
pub(crate) struct Flow<'a> {
    pub(crate) pipes: &'a BTreeMap<BlockPos, Pipe>,
    pub(crate) used: BTreeMap<BlockPos, u32>,
}

impl Flow<'_> {
    fn room(&self, p: BlockPos) -> u32 {
        PORT_PER_S - self.used.get(&p).copied().unwrap_or(0)
    }

    /// 从 `start` 找能收 `k` 的谐罐。返回罐位置与沿途管段。
    fn route(
        &self,
        tanks: &BTreeMap<BlockPos, Tank>,
        source: BlockPos,
        start: BlockPos,
        k: Kind,
    ) -> Option<(BlockPos, Vec<BlockPos>)> {
        let accepts = |p: BlockPos| {
            p != source
                && tanks.get(&p).is_some_and(|t| {
                    t.held.keys().all(|h| *h == k) && total(&t.held) < t.kind.capacity()
                })
        };
        if accepts(start) {
            return Some((start, Vec::new()));
        }
        let open =
            |p: BlockPos| self.pipes.get(&p).is_some_and(|s| s.passes(k)) && self.room(p) > 0;
        if !open(start) {
            return None;
        }
        let mut parent = BTreeMap::new();
        let mut seen = BTreeSet::from([start]);
        let mut queue = VecDeque::from([start]);
        while let Some(at) = queue.pop_front() {
            for d in Dir::ALL {
                let next = d.step(at, 1);
                if accepts(next) {
                    let mut path = vec![at];
                    while let Some(&p) = parent.get(path.last()?) {
                        path.push(p);
                    }
                    return Some((next, path));
                }
                if open(next) && seen.insert(next) {
                    parent.insert(next, at);
                    queue.push_back(next);
                }
            }
        }
        None
    }

    /// 泵走一个整秒，返回是否有谐质移动。
    pub(crate) fn pump(
        &mut self,
        tanks: &mut BTreeMap<BlockPos, Tank>,
        pos: BlockPos,
        unit: PumpUnit,
    ) -> bool {
        let source = unit.dir.step(pos, -1);
        let Some((&k, &have)) = tanks.get(&source).and_then(|t| t.held.iter().next()) else {
            return false;
        };
        let Some((to, path)) = self.route(tanks, source, unit.dir.step(pos, 1), k) else {
            return false;
        };
        let Some(dest) = tanks.get(&to) else {
            return false;
        };
        let free = dest.kind.capacity() - total(&dest.held);
        let segment = path
            .iter()
            .map(|p| self.room(*p))
            .min()
            .unwrap_or(PORT_PER_S);
        let moved = Pump::default().push(1000, have, free, segment);
        if moved == 0 {
            return false;
        }
        for p in path {
            *self.used.entry(p).or_insert(0) += moved;
        }
        if let Some(t) = tanks.get_mut(&source) {
            sub(&mut t.held, k, moved);
        }
        if let Some(t) = tanks.get_mut(&to) {
            add(&mut t.held, k, moved);
        }
        true
    }
}
