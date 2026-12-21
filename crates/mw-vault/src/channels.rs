//! 通道分配：线缆段限额、控制核总额，以及没有控制器的小网。
//!
//! 首版用最近优先，算法放在本模块里，更换时需重新评审路径与竞争样例。

use std::collections::{BTreeMap, BTreeSet};

use crate::routing::{distances, neighbors, route};
use crate::{Cell, DeviceId};

pub const LIGHT_CAP: u32 = 4;
pub const TRUNK_CAP: u32 = 24;
pub const CORE_CHANNELS: u32 = 32;
pub const MAX_CORES: usize = 4;
/// 没有控制器的小网最多接入的占通道设备数。
pub const SMALL_NET_MAX: usize = 6;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LineKind {
    Light,
    Trunk,
}

impl LineKind {
    pub fn cap(self) -> u32 {
        match self {
            LineKind::Light => LIGHT_CAP,
            LineKind::Trunk => TRUNK_CAP,
        }
    }
}

/// 占 1 条通道的设备种类：终端、驱动器、外部存储接口、供料口、隔离口。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeviceKind {
    Terminal,
    Rack,
    ExtPort,
    Feed,
    Gate,
}

/// 线缆、控制核和占通道设备的摆放。线缆与控制核导电，设备是挂在导电格旁的叶子。
#[derive(Clone, Debug, Default)]
pub struct Layout {
    pub lines: BTreeMap<Cell, LineKind>,
    pub cores: BTreeSet<Cell>,
    pub devices: BTreeMap<DeviceId, (DeviceKind, Cell)>,
}

/// 每台设备的结果，可直接显示给玩家。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Verdict {
    /// 在线，附分配路径（从设备一侧到控制器一侧经过的导电格）。
    Online { path: Vec<Cell> },
    /// 路径上这一段线缆已占满。
    LineFull { cell: Cell },
    /// 控制核的通道总额用完。
    NoChannel,
    /// 小网设备超过 6 台，需要控制器。
    NeedsController,
    /// 没有挨着任何线缆或控制核。
    Unreachable,
    /// 网络里有两个互不相连的控制器结构，整体离线。
    Conflict,
    /// 控制器超过 4 块控制核。
    TooManyCores,
}

impl Verdict {
    pub fn online(&self) -> bool {
        matches!(self, Verdict::Online { .. })
    }
}

impl Layout {
    fn conducts(&self, c: &Cell) -> bool {
        self.lines.contains_key(c) || self.cores.contains(c)
    }

    /// 导电格的连通块，以及每格所属块的序号。
    fn components(&self) -> (Vec<BTreeSet<Cell>>, BTreeMap<Cell, usize>) {
        let mut label: BTreeMap<Cell, usize> = BTreeMap::new();
        let mut out = Vec::new();
        for &start in self.lines.keys().chain(self.cores.iter()) {
            if label.contains_key(&start) {
                continue;
            }
            label.insert(start, out.len());
            let mut comp = BTreeSet::from([start]);
            let mut stack = vec![start];
            while let Some(c) = stack.pop() {
                for n in neighbors(c) {
                    if self.conducts(&n) && comp.insert(n) {
                        label.insert(n, out.len());
                        stack.push(n);
                    }
                }
            }
            out.push(comp);
        }
        (out, label)
    }

    /// 给每台设备算出结果。互不相连的网络分别计算。
    pub fn allocate(&self) -> BTreeMap<DeviceId, Verdict> {
        self.allocate_labelled().0
    }

    /// 同 [`Layout::allocate`]，另给出每个导电格所属网络的序号。
    pub fn allocate_labelled(&self) -> (BTreeMap<DeviceId, Verdict>, BTreeMap<Cell, usize>) {
        let mut out = BTreeMap::new();
        let (comps, label) = self.components();
        // 设备夹在几张网之间时归先发现的那张。
        let owner = |at: Cell| neighbors(at).iter().filter_map(|n| label.get(n)).min();
        let mut members: Vec<Vec<DeviceId>> = vec![Vec::new(); comps.len()];
        for (&id, &(_, at)) in &self.devices {
            match owner(at) {
                Some(&i) => members[i].push(id),
                None => {
                    out.insert(id, Verdict::Unreachable);
                }
            }
        }
        for (comp, ids) in comps.iter().zip(members) {
            self.allocate_net(comp, &ids, &mut out);
        }
        (out, label)
    }

    fn allocate_net(
        &self,
        comp: &BTreeSet<Cell>,
        ids: &[DeviceId],
        out: &mut BTreeMap<DeviceId, Verdict>,
    ) {
        let cores: BTreeSet<Cell> = comp
            .iter()
            .filter(|c| self.cores.contains(*c))
            .copied()
            .collect();
        if cores.is_empty() {
            return self.allocate_small(comp, ids, out);
        }
        let mut groups = 0;
        let mut seen: BTreeSet<Cell> = BTreeSet::new();
        let mut biggest = 0;
        for &c in &cores {
            if seen.contains(&c) {
                continue;
            }
            groups += 1;
            let mut n = 0;
            let mut stack = vec![c];
            seen.insert(c);
            while let Some(x) = stack.pop() {
                n += 1;
                for y in neighbors(x) {
                    if cores.contains(&y) && seen.insert(y) {
                        stack.push(y);
                    }
                }
            }
            biggest = biggest.max(n);
        }
        let fail = if groups > 1 {
            Some(Verdict::Conflict)
        } else if biggest > MAX_CORES {
            Some(Verdict::TooManyCores)
        } else {
            None
        };
        if let Some(v) = fail {
            return ids.iter().for_each(|&id| {
                out.insert(id, v.clone());
            });
        }
        let dist = distances(comp, &cores);
        let mut budget = CORE_CHANNELS * cores.len() as u32;
        let mut used: BTreeMap<Cell, u32> = BTreeMap::new();
        let mut order: Vec<(usize, DeviceId, Vec<Cell>)> = Vec::new();
        for &id in ids {
            let path = route(&dist, self.devices[&id].1).expect("device is attached");
            order.push((path.len(), id, path));
        }
        order.sort_by_key(|(hops, id, _)| (*hops, *id));
        for (_, id, path) in order {
            out.insert(id, self.take(&mut budget, &mut used, path));
        }
    }

    /// 一次占用：线缆段限额与控制核总额都够才扣，失败时都不扣。
    fn take(&self, budget: &mut u32, used: &mut BTreeMap<Cell, u32>, path: Vec<Cell>) -> Verdict {
        let lines: Vec<Cell> = path
            .iter()
            .filter(|c| self.lines.contains_key(*c))
            .copied()
            .collect();
        if let Some(&cell) = lines
            .iter()
            .find(|c| used.get(*c).copied().unwrap_or(0) >= self.lines[*c].cap())
        {
            return Verdict::LineFull { cell };
        }
        if *budget == 0 {
            return Verdict::NoChannel;
        }
        *budget -= 1;
        for c in lines {
            *used.entry(c).or_insert(0) += 1;
        }
        Verdict::Online { path }
    }

    /// 无控制器：以编号最小的设备为起点，按编号升序逐台核对路径，最多接入 6 台。
    fn allocate_small(
        &self,
        comp: &BTreeSet<Cell>,
        ids: &[DeviceId],
        out: &mut BTreeMap<DeviceId, Verdict>,
    ) {
        let mut ids = ids.to_vec();
        ids.sort_unstable();
        let Some(&origin) = ids.first() else { return };
        let start: BTreeSet<Cell> = neighbors(self.devices[&origin].1)
            .into_iter()
            .filter(|n| comp.contains(n))
            .collect();
        let dist = distances(comp, &start);
        let mut used: BTreeMap<Cell, u32> = BTreeMap::new();
        let mut online = 0;
        for id in ids {
            if online >= SMALL_NET_MAX {
                out.insert(id, Verdict::NeedsController);
                continue;
            }
            let path = if id == origin {
                Some(Vec::new())
            } else {
                route(&dist, self.devices[&id].1)
            };
            let verdict = match path {
                None => Verdict::Unreachable,
                Some(path) => {
                    let mut budget = u32::MAX;
                    self.take(&mut budget, &mut used, path)
                }
            };
            online += usize::from(verdict.online());
            out.insert(id, verdict);
        }
    }
}
