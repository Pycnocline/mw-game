//! 组件拼成的设备：几种独立方块挨着放就算一组，没有哪一块代表整台。
//!
//! 干活的是工位，摆几个就有几倍产量；控制柜、配电柜、上下料台是配套，各厂共用，每台最多带
//! [`STATIONS_PER_MODULE`] 个工位。配套不够时，按坐标排在后面的工位停着，并记下缺哪样。
//! 不用配套的整机不进组，挨着柜子也各算各的。两组挨在一起就并成一组，配套合起来算。挨着是指占的长方体有一面相贴，只碰到棱或角不算。

use std::collections::{BTreeMap, BTreeSet};

use mw_world::{BlockId, BlockPos};

use crate::catalog::{Catalog, Part};

/// 一台配套最多带几个工位（暂定）。
pub const STATIONS_PER_MODULE: usize = 4;

/// 配套组件的种类。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Module {
    /// 控制柜。
    Control,
    /// 配电柜。
    Power,
    /// 上下料台。
    Loader,
}

/// 组件占的长方体，相对主格，两头都含；单格方块就是全零。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Span {
    /// 最小一角。
    pub min: [i32; 3],
    /// 最大一角。
    pub max: [i32; 3],
}

impl Span {
    fn at(self, p: BlockPos) -> Self {
        let home = [p.x, p.y, p.z];
        Self {
            min: [0, 1, 2].map(|i| home[i] + self.min[i]),
            max: [0, 1, 2].map(|i| home[i] + self.max[i]),
        }
    }

    /// 有一面相贴。
    fn touches(&self, other: &Self) -> bool {
        // 每个方向上隔开几格：负数和零是重叠，1 是正好挨着。
        let gaps = [0, 1, 2].map(|i| (self.min[i] - other.max[i]).max(other.min[i] - self.max[i]));
        gaps.iter().all(|&g| g <= 1) && gaps.iter().filter(|&&g| g == 1).count() == 1
    }
}

/// 一组挨着的组件。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Rig {
    /// 工位与设备下标，按坐标升序。
    pub stations: BTreeMap<BlockPos, usize>,
    pub modules: BTreeMap<BlockPos, Module>,
    /// 关着的控制柜，不带工位。
    pub off: BTreeSet<BlockPos>,
    /// 停着的工位各缺什么。
    pub lacking: BTreeMap<BlockPos, BTreeSet<Module>>,
}

/// 一间厂房里的全部组。
#[derive(Clone, Debug, Default)]
pub(crate) struct Rigs {
    groups: Vec<Rig>,
    owner: BTreeMap<BlockPos, usize>,
}

impl Rigs {
    /// 把这些组件分组，并给每个工位配上配套；`off` 是关着的控制柜。
    pub fn assemble(
        catalog: &Catalog,
        pieces: &BTreeMap<BlockPos, BlockId>,
        off: &BTreeSet<BlockPos>,
    ) -> Self {
        let whole = |b: BlockId| match catalog.part(b) {
            Some(Part::Device(i)) => catalog.devices.get(i).is_none_or(|d| d.modules.is_empty()),
            _ => false,
        };
        let span = |(&p, b): (&BlockPos, &BlockId)| {
            let own = catalog.spans.get(b).copied().unwrap_or_default();
            (own.at(p), p, whole(*b))
        };
        let mut boxes: Vec<_> = pieces.iter().map(span).collect();
        boxes.sort_unstable_by_key(|(s, p, _)| (s.min[0], *p));
        let mut root: Vec<usize> = (0..boxes.len()).collect();
        for i in 0..boxes.len() {
            for j in i + 1..boxes.len() {
                if boxes[j].0.min[0] > boxes[i].0.max[0] + 1 {
                    break;
                }
                let apart = boxes[i].2 || boxes[j].2;
                if !apart && boxes[i].0.touches(&boxes[j].0) {
                    let (a, b) = (find(&mut root, i), find(&mut root, j));
                    root[a.max(b)] = a.min(b);
                }
            }
        }
        let mut out = Self::default();
        let mut slot = BTreeMap::new();
        for (i, &(_, pos, _)) in boxes.iter().enumerate() {
            let group = *slot.entry(find(&mut root, i)).or_insert_with(|| {
                out.groups.push(Rig::default());
                out.groups.len() - 1
            });
            let rig = &mut out.groups[group];
            match catalog.part(pieces[&pos]) {
                Some(Part::Device(index)) => drop(rig.stations.insert(pos, index)),
                Some(Part::Module(kind)) => drop(rig.modules.insert(pos, kind)),
                _ => continue,
            }
            if off.contains(&pos) {
                rig.off.insert(pos);
            }
            out.owner.insert(pos, group);
        }
        for rig in &mut out.groups {
            rig.supply(catalog);
        }
        out
    }

    /// 能干活的工位。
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

    /// 停着的工位缺的配套，全厂合在一起。
    pub fn lacking(&self) -> BTreeSet<Module> {
        let all = self.groups.iter().flat_map(|r| r.lacking.values());
        all.flatten().copied().collect()
    }
}

impl Rig {
    fn supply(&mut self, catalog: &Catalog) {
        let mut left: BTreeMap<Module, usize> = BTreeMap::new();
        for (_, &kind) in self.modules.iter().filter(|(p, _)| !self.off.contains(p)) {
            *left.entry(kind).or_default() += STATIONS_PER_MODULE;
        }
        for (&pos, &index) in &self.stations {
            let needs = catalog.devices.get(index).map_or(&[][..], |d| &d.modules);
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

    fn cube(at: [i32; 3], size: i32) -> Span {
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
