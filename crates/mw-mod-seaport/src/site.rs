//! 码头调度台、岸桥和航线号。

use std::collections::{BTreeMap, BTreeSet};

use mw_sea_lane::{Lanes, Pos, Stock, Voyage};
use mw_world::{BlockId, BlockPos, BlockRegistry};

use crate::berth::Crane;

/// 岸桥离调度台最远多少格（水平，暂定）。
pub const REACH: i32 = 48;
/// 航线号的上限；0 表示不通航。
pub const MAX_ROUTE: u16 = 999;
/// 调度台自己每秒用多少电（暂定）。
pub const DESK_POWER: u64 = 40;
/// 一台岸桥每秒用多少电（暂定）。
pub const CRANE_POWER: u64 = 160;

/// 一座调度台。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Desk {
    /// 航线号，0 是没设。
    pub route: u16,
    /// 电够不够。
    pub powered: bool,
}

/// 调度台的进出货口：宿主接到管道能碰到的库存上。
pub trait DockIo {
    /// 从调度台的进货格取走货，各种合计最多 `room` 件，返回取到的货。
    fn pull(&mut self, desk: BlockPos, room: u64) -> Vec<(u32, u64)>;
    /// 往调度台的出货格放货，返回放下的件数。
    fn push(&mut self, desk: BlockPos, item: u32, n: u64) -> u64;
}

/// 一个世界里的全部港口。
#[derive(Clone, Debug, Default)]
pub struct SeaportSite {
    /// 调度台各朝向的方块。
    pub(crate) desk_blocks: BTreeSet<BlockId>,
    /// 岸桥各朝向的方块，和朝向编号。
    pub(crate) crane_blocks: BTreeMap<BlockId, u8>,
    pub(crate) water: Option<BlockId>,
    pub(crate) desks: BTreeMap<Pos, Desk>,
    pub(crate) cranes: BTreeMap<Pos, Crane>,
    pub(crate) lanes: Lanes,
}

pub(crate) fn key(p: BlockPos) -> Pos {
    [p.x, p.y, p.z]
}

pub(crate) fn at(p: Pos) -> BlockPos {
    BlockPos::new(p[0], p[1], p[2])
}

impl SeaportSite {
    /// 按方块表认出调度台、岸桥和水；名字不带 `base:`，没有的就认不出。
    pub fn new(blocks: &dyn BlockRegistry, desk: &str, crane: &str) -> Self {
        let find = |name: &str| blocks.lookup(&format!("base:{name}"));
        let turns = |first: BlockId| {
            let n = blocks.state(first).map_or(1, |s| s.kind.variants());
            (0..n).map(move |i| (BlockId(first.0 + u32::from(i)), i % 4))
        };
        Self {
            desk_blocks: find(desk)
                .into_iter()
                .flat_map(turns)
                .map(|t| t.0)
                .collect(),
            crane_blocks: find(crane).into_iter().flat_map(turns).collect(),
            water: find("water"),
            ..Self::default()
        }
    }

    /// 某座调度台的航线号；那里没有调度台为 `None`。
    pub fn route(&self, desk: BlockPos) -> Option<u16> {
        self.desks.get(&key(desk)).map(|d| d.route)
    }

    /// 改航线号，不是调度台或号太大返回 `false`。
    /// 原来那条航线散掉，船上的货卸进这座码头的到货堆场。
    pub fn set_route(&mut self, desk: BlockPos, route: u16) -> bool {
        let p = key(desk);
        let Some(d) = self.desks.get_mut(&p).filter(|_| route <= MAX_ROUTE) else {
            return false;
        };
        if d.route != route {
            d.route = route;
            self.lanes.unlink(p);
            self.relink();
        }
        true
    }

    /// 每座调度台连同它管的岸桥每秒要多少电；没通航的只算调度台。
    pub fn demands(&self) -> Vec<(BlockPos, u64)> {
        let cranes = self.assigned();
        let need = |p: &Pos| {
            let n = cranes.get(p).copied().unwrap_or(0);
            let linked = self.lanes.partner(*p).is_some();
            DESK_POWER
                + if linked {
                    u64::from(n) * CRANE_POWER
                } else {
                    0
                }
        };
        self.desks.keys().map(|p| (at(*p), need(p))).collect()
    }

    /// 告诉某座调度台这一段电够不够；不够时岸桥停下，在海上的船照走。
    pub fn set_power(&mut self, desk: BlockPos, on: bool) {
        let Some(d) = self.desks.get_mut(&key(desk)) else {
            return;
        };
        if d.powered != on {
            d.powered = on;
            self.staff();
        }
    }

    /// 按游戏时间推进：先收进货，再走船，最后把到的货放到出货格。
    pub fn advance(&mut self, ms: u64, io: &mut dyn DockIo) {
        for &p in self.desks.keys() {
            // 没通航的码头不收货，免得货进来了又运不走。
            if self.lanes.partner(p).is_none() {
                continue;
            }
            let room = self.lanes.room(p);
            if room > 0 {
                for (item, n) in io.pull(at(p), room) {
                    self.lanes.deliver(p, item, n);
                }
            }
        }
        self.lanes.advance(ms);
        for &p in self.desks.keys() {
            let arrived: Stock = self.lanes.yards(p).map_or_else(Stock::new, |y| y.1.clone());
            for (item, n) in arrived {
                let put = io.push(at(p), item, n);
                self.lanes.collect(p, item, put);
            }
        }
    }

    /// 全部在航线上的船，画面用。
    pub fn voyages(&self) -> impl Iterator<Item = Voyage> + '_ {
        self.lanes.voyages()
    }

    /// `crane` 处的岸桥此刻有没有在吊箱子；那里不是岸桥为 `None`。
    pub fn lifting(&self, crane: BlockPos) -> Option<bool> {
        let wet = self.cranes.get(&key(crane))?.water.is_some();
        let desk = self.nearest(key(crane)).filter(|_| wet);
        Some(desk.is_some_and(|d| self.lanes.lifting(d)))
    }

    /// 每座调度台管几台能用的岸桥；离两座一样近时归坐标小的。
    pub(crate) fn assigned(&self) -> BTreeMap<Pos, u32> {
        let mut out = BTreeMap::new();
        for (crane, _) in self.cranes.iter().filter(|(_, c)| c.water.is_some()) {
            if let Some(desk) = self.nearest(*crane) {
                *out.entry(desk).or_default() += 1;
            }
        }
        out
    }

    pub(crate) fn nearest(&self, crane: Pos) -> Option<Pos> {
        let far = |d: &Pos| {
            let gap = |i: usize| i64::from(d[i]) - i64::from(crane[i]);
            gap(0).pow(2) + gap(2).pow(2)
        };
        let near = self.desks.keys().map(|d| (far(d), *d)).min()?;
        (near.0 <= i64::from(REACH).pow(2)).then_some(near.1)
    }

    /// 把能用的岸桥台数告诉航线；断电的码头算没有岸桥。
    pub(crate) fn staff(&mut self) {
        let cranes = self.assigned();
        for (p, desk) in &self.desks {
            let n = cranes.get(p).copied().unwrap_or(0);
            self.lanes.set_port(*p, if desk.powered { n } else { 0 });
        }
    }

    /// 同号的调度台按坐标先后两两配上；已经通航的不动。
    pub(crate) fn relink(&mut self) {
        let mut waiting: BTreeMap<u16, Vec<Pos>> = BTreeMap::new();
        for (p, d) in self.desks.iter().filter(|(_, d)| d.route > 0) {
            waiting.entry(d.route).or_default().push(*p);
        }
        for same in waiting.into_values() {
            if same.iter().any(|p| self.lanes.partner(*p).is_some()) {
                continue;
            }
            let pairs = same.iter().enumerate();
            let mut pairs = pairs.flat_map(|(i, a)| same[i + 1..].iter().map(move |b| (*a, *b)));
            // 离得太近的配不上，接着试下一对。
            pairs.find(|&(a, b)| self.lanes.link(a, b).is_ok());
        }
    }
}
