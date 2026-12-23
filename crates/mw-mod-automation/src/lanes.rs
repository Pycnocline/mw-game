//! 全部调度台共看的一张有向运输图，以及按物品和包量缓存的路线。
//!
//! 线路的增减才重建图。余量变化先换算成“这条线装不装得下一包”，结果没变就沿用上次的路线。
//! 缓存只由传入的线路与余量推出，不进存档，丢掉后重算得到同样的结果。一段时间没人查的路线会丢掉。
use crate::{live::Binding, Route};
use mw_pathfind::{search, Cell, Graph, Tree};
use mw_runtime::Coord;
use std::collections::{BTreeMap, BTreeSet};

/// 一条有向运输线的固定部分。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Lane {
    /// 起点箱。
    pub from: Cell,
    /// 终点箱。
    pub to: Cell,
    /// 所有管段的服务时长，毫秒。
    pub ms: u32,
}

// 每个箱子和每条运输线独立编号，允许平行线和单向环路。箱子是 [编号, 0, 0]，线路是 [下标, 1, 0]。
// 图的节点费用必须为正。把线路的 1ms 移给其目标箱，起点的 1ms 在读数中扣回。
#[derive(Default)]
struct Links {
    lanes: Vec<Lane>,
    ids: BTreeMap<Cell, usize>,
    cells: Vec<Cell>,
    /// 每个箱子的出线，按线路顺序。同样快的路线取靠前的线路。
    out: Vec<Vec<Cell>>,
    /// 每条线路的终点箱。
    ends: Vec<Cell>,
}

impl Links {
    fn build(lanes: Vec<Lane>) -> Self {
        let mut links = Self::default();
        for (i, lane) in lanes.iter().enumerate() {
            let (from, to) = (links.terminal(lane.from), links.terminal(lane.to));
            links.ends.push([to as Coord, 0, 0]);
            // 不足 2ms 的线路分不出正的费用，不参与寻路。
            if lane.ms >= 2 {
                links.out[from].push([i as Coord, 1, 0]);
            }
        }
        links.lanes = lanes;
        links
    }
    fn terminal(&mut self, at: Cell) -> usize {
        let next = self.cells.len();
        let id = *self.ids.entry(at).or_insert(next);
        if id == next {
            self.cells.push(at);
            self.out.push(Vec::new());
        }
        id
    }
}

/// `fits` 为空表示不看余量，只看连没连上。
struct View<'a> {
    links: &'a Links,
    fits: Option<&'a [bool]>,
}
impl Graph for View<'_> {
    fn neighbors(&self, c: Cell, out: &mut Vec<Cell>) {
        let i = c[0] as usize;
        if c[1] == 0 {
            out.extend_from_slice(&self.links.out[i]);
        } else {
            out.push(self.links.ends[i]);
        }
    }
    fn service_ms(&self, c: Cell) -> Option<u32> {
        Some(if c[1] == 0 {
            1
        } else {
            self.links.lanes[c[0] as usize].ms - 1
        })
    }
    fn packet(&self, c: Cell) -> u32 {
        let fits = c[1] == 0 || self.fits.is_none_or(|f| f[c[0] as usize]);
        if fits {
            u32::MAX
        } else {
            0
        }
    }
}

type Ends = (Cell, Cell);

/// 每隔这么久的游戏时间清一次没人再查的路线。调度台每秒查一次，在用的不会被清掉。
const SWEEP_MS: u64 = 10_000;

/// 一条算好的路线，和最近一次查它时的清理轮次。
struct Found {
    route: Route,
    used: u64,
}

impl Links {
    /// 从头寻一次路。`linked` 记着两端不看余量时连没连上。
    fn route(
        &self,
        ends: Ends,
        packet: u32,
        fits: &[bool],
        linked: &mut BTreeMap<Ends, bool>,
    ) -> Route {
        let (Some(&from), Some(&to)) = (self.ids.get(&ends.0), self.ids.get(&ends.1)) else {
            return Route::Unreachable;
        };
        let (from, to) = ([from as Coord, 0, 0], [to as Coord, 0, 0]);
        let find = |fits| -> Tree { search(&View { links: self, fits }, from, packet) };
        let tree = find(Some(fits));
        if let (Some(ms), Some(path)) = (tree.time(to), tree.path(to)) {
            let chests = path.into_iter().filter(|c| c[1] == 0);
            let mut path: Vec<Cell> = chests.map(|c| self.cells[c[0] as usize]).collect();
            // 原地收集会沿用含线路格的大缓冲区，路线要长期留着，收到实际大小。
            path.shrink_to_fit();
            return Route::Ready {
                path,
                travel_ms: ms - 1,
            };
        }
        let joined = linked
            .entry(ends)
            .or_insert_with(|| find(None).time(to).is_some());
        if *joined {
            Route::Blocked
        } else {
            Route::Unreachable
        }
    }
}

/// 一种物品、一个包量下各线路装不装得下，以及由此得出的路线。
struct Cargo {
    round: u64,
    fits: Vec<bool>,
    routes: BTreeMap<Ends, Found>,
}

/// 共用的运输图。每次物流状态变化后先 [`Lanes::refresh`]，再让各调度台查询。
#[derive(Default)]
pub struct Lanes {
    revision: Option<u64>,
    round: u64,
    swept_ms: u64,
    sweep: u64,
    links: Links,
    linked: BTreeMap<Ends, bool>,
    cargo: BTreeMap<(u32, u32), Cargo>,
}

impl Lanes {
    /// 换成物流在 `revision` 时的线路。修订号没变时不读 `lanes`；线路没变时保留图。
    /// 修订号只在同一段物流历史里可比，物流换成另一份存档时要换新的 `Lanes`。
    /// `now_ms` 是游戏时间，只用来决定何时清理没人再查的路线，不影响结果。
    pub fn refresh(&mut self, now_ms: u64, revision: u64, lanes: impl IntoIterator<Item = Lane>) {
        if now_ms.abs_diff(self.swept_ms) >= SWEEP_MS {
            self.swept_ms = now_ms;
            self.drop_unused();
        }
        if self.revision.replace(revision) == Some(revision) {
            return;
        }
        // 上一轮没人查过的物品不再留着。
        let last = self.round;
        self.cargo.retain(|_, c| c.round == last);
        self.round += 1;
        let mut same = 0;
        let mut lanes = lanes.into_iter().peekable();
        while lanes.peek().is_some() && lanes.peek() == self.links.lanes.get(same) {
            lanes.next();
            same += 1;
        }
        if lanes.peek().is_none() && same == self.links.lanes.len() {
            return;
        }
        let mut all = self.links.lanes[..same].to_vec();
        all.extend(lanes);
        self.links = Links::build(all);
        self.linked.clear();
        self.cargo.clear();
    }

    /// 丢掉上次清理以来没人查过的路线。
    fn drop_unused(&mut self) {
        let sweep = self.sweep;
        self.cargo.retain(|_, c| {
            c.routes.retain(|_, r| r.used == sweep);
            !c.routes.is_empty()
        });
        let live: BTreeSet<_> = self.cargo.values().flat_map(|c| c.routes.keys()).collect();
        self.linked.retain(|ends, _| live.contains(ends));
        self.sweep += 1;
    }

    /// `binding` 的当前路线。`room` 按线路下标给出该物品此刻能放进的数量。
    pub(crate) fn route(&mut self, binding: &Binding, room: impl Fn(usize) -> u32) -> &Route {
        let (links, packet) = (&self.links, binding.packet);
        let cargo = self
            .cargo
            .entry((binding.item, packet))
            .or_insert_with(|| Cargo {
                round: 0,
                fits: Vec::new(),
                routes: BTreeMap::new(),
            });
        if cargo.round != self.round {
            cargo.round = self.round;
            let mut changed = cargo.fits.len() != links.lanes.len();
            cargo.fits.resize(links.lanes.len(), false);
            for (i, fit) in cargo.fits.iter_mut().enumerate() {
                let now = room(i) >= packet;
                changed |= std::mem::replace(fit, now) != now;
            }
            if changed {
                cargo.routes.clear();
            }
        }
        let (ends, linked) = ((binding.from, binding.to), &mut self.linked);
        let fits = &cargo.fits;
        let found = cargo.routes.entry(ends).or_insert_with(|| Found {
            route: links.route(ends, packet, fits, linked),
            used: 0,
        });
        found.used = self.sweep;
        &found.route
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn routes_nobody_asks_for_are_dropped_even_when_logistics_stands_still() {
        let line = |x| Lane {
            from: [x, 0, 0],
            to: [x + 1, 0, 0],
            ms: 5,
        };
        let mut lanes = Lanes::default();
        let ask = |lanes: &mut Lanes, now, from, packet| {
            let binding = Binding::new("k", 1, [from, 0, 0], [300, 0, 0], packet).unwrap();
            lanes.refresh(now, 7, (0..300).map(line));
            lanes.route(&binding, |_| 64).clone()
        };
        let kept = ask(&mut lanes, 0, 0, 1);
        // 每秒换一个起点，再换一种包量。一直在查的那条留着，其余只留最近两轮。
        for t in 1..200 {
            ask(&mut lanes, t * 1000, t as Coord, 1);
            ask(&mut lanes, t * 1000, t as Coord, 1 + t as u32);
            assert_eq!(ask(&mut lanes, t * 1000, 0, 1), kept);
            let routes: usize = lanes.cargo.values().map(|c| c.routes.len()).sum();
            assert!(routes <= 45, "第 {t} 秒留着 {routes} 条路线");
            assert!(
                lanes.cargo.len() <= 23,
                "第 {t} 秒留着 {} 种包量",
                lanes.cargo.len()
            );
        }
    }
}
