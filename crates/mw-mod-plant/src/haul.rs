//! 厂内搬运：贴地的口由地面机器人沿过道送，够不着的走顶棚下的搬运车。
//!
//! 进料口到设备、设备到出料口的固体货要在路上走一段，走到才算数。
//!
//! 每个口每秒发一次车，货多就分成几车，各去（来自）不同的设备。车上的货只记在这里，发车时从口或待发货里扣掉，到站时再加上，
//! 所以每件货只归一处。流体走管道，不经过这里。画面按 [`Trip`] 插值画车，画不画都不影响结果。

use std::collections::BTreeMap;

use mw_enclosure::Interior;
use mw_plant_line::{Ledger, Line, Res, Stock, TICK_MS};
use mw_world::{coord, BlockPos, Coord};

use crate::aisle::Aisles;
use crate::catalog::Catalog;
use crate::site::PlantSite;
use crate::view::{HallIo, PortKind};

/// 一个口一秒的通过量，按件算（暂定）。
pub(crate) const LOAD: u64 = 64;
/// 每车最多装多少件（暂定）。
const CART: u64 = 16;
/// 每台设备在厂里至多备几批料（暂定）；多的留在口外，不让一间厂房把仓库搬空。
const KEEP: u64 = 64;
/// 走一格要多久（暂定：每秒 4 格）。
const MS_PER_BLOCK: u64 = 250;
/// 一个口两次发车之间隔多少刻。
const EVERY: u64 = 1_000 / TICK_MS;
/// 车平走时最多比两头高出多少格；厂房再高也不往上爬。
const RISE: i32 = 4;

/// 在路上的一车货。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Trip {
    /// 什么货。
    pub res: Res,
    /// 多少件。
    pub n: u64,
    /// 从哪一格出发。
    pub from: BlockPos,
    /// 到哪一格。
    pub to: BlockPos,
    /// 全程要走的游戏时间。
    pub total_ms: u64,
    /// 还要走多久；0 表示已经到站，在等出料口腾出地方。
    pub left_ms: u64,
    /// 是否往出料口送。
    pub outbound: bool,
    /// 地面机器人依次经过的转折点（含两头）；空的表示走顶棚下的搬运车。
    pub route: Vec<BlockPos>,
}

/// 一间厂房的全部车次。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Haul {
    /// 按发车先后。
    pub trips: Vec<Trip>,
    /// 走过的刻数，决定各口何时发车。
    pub clock: u64,
    /// 发过的车数，用来轮流分给各台设备。
    pub sent: u64,
}

/// 厂里的口与设备。
pub(crate) struct Floor<'a> {
    pub catalog: &'a Catalog,
    pub ports: &'a BTreeMap<BlockPos, PortKind>,
    pub devices: &'a BTreeMap<BlockPos, usize>,
    /// 车速倍数。
    pub speed: u64,
    /// 成形后的内部；没成形时不发车。
    pub interior: Option<&'a Interior>,
}

impl Floor<'_> {
    /// 用得上（或做得出）这种货的设备里轮到的那台。
    fn device(&self, res: Res, outbound: bool, turn: u64) -> Option<BlockPos> {
        let Res::Item(item) = res else {
            return None;
        };
        let fits: Vec<bool> = self
            .catalog
            .devices
            .iter()
            .map(|d| {
                let side = match outbound {
                    true => &d.recipe.outputs,
                    false => &d.recipe.inputs,
                };
                side.iter().any(|&(i, _)| i == item)
            })
            .collect();
        let hit = || {
            let all = self.devices.iter();
            all.filter(|(_, &i)| fits.get(i) == Some(&true))
        };
        let count = hit().count() as u64;
        let at = turn.checked_rem(count)?;
        hit().nth(at as usize).map(|(&p, _)| p)
    }

    /// 厂里还缺多少这种料：设备各备 [`KEEP`] 批，减去库存和路上的。没有设备用就是 0。
    fn room(&self, res: Res, trips: &[Trip], ledger: &Ledger) -> u64 {
        let batch = |i: &usize| -> u64 {
            let recipe = self.catalog.devices.get(*i).map(|d| &d.recipe);
            let amount = recipe.map_or(0, |r| match res {
                Res::Item(item) => sum(&r.inputs, item),
                Res::Fluid(fluid) => sum(&r.fluids.inputs, fluid),
            });
            u64::from(amount)
        };
        let want: u64 = self.devices.values().map(batch).sum::<u64>() * KEEP;
        let coming = trips.iter().filter(|t| !t.outbound && t.res == res);
        let held = [&ledger.inbound, &ledger.stock].map(|s| s.get(&res).copied().unwrap_or(0));
        want.saturating_sub(coming.map(|t| t.n).sum::<u64>() + held[0] + held[1])
    }

    pub fn ports(&self, kind: PortKind) -> impl Iterator<Item = BlockPos> + '_ {
        let all = self.ports.iter();
        all.filter(move |(_, &k)| k == kind).map(|(&p, _)| p)
    }
}

fn sum<K: PartialEq>(list: &[(K, u32)], key: K) -> u32 {
    let hits = list.iter().filter(|(k, _)| *k == key);
    hits.map(|&(_, n)| n).sum()
}

impl Haul {
    /// 各口错开发车，不挤在同一刻。
    fn due(&self, port: BlockPos) -> bool {
        let phase = i64::from(port.x) * 7 + i64::from(port.y) * 3 + i64::from(port.z) * 13;
        (self.clock + phase.rem_euclid(EVERY as i64) as u64) % EVERY == 0
    }

    fn send(
        &mut self,
        floor: &Floor,
        aisles: &mut Aisles,
        (res, n): (Res, u64),
        (from, to): (BlockPos, BlockPos),
        outbound: bool,
    ) {
        let (port, device) = if outbound { (to, from) } else { (from, to) };
        let road = floor
            .interior
            .filter(|_| port != device)
            .and_then(|i| aisles.route(i, port, device));
        let (route, far) = match road {
            // 两头各加一格，是装货和卸货时靠上去的那一步。
            Some((mut stops, steps)) => {
                if outbound {
                    stops.reverse();
                }
                (stops, steps + 2)
            }
            None => {
                let far = [from.x - to.x, from.y - to.y, from.z - to.z];
                let far = far.iter().map(|d| u64::from(d.unsigned_abs())).sum();
                (Vec::new(), far)
            }
        };
        let total_ms = far * MS_PER_BLOCK / floor.speed.max(1);
        self.sent += 1;
        self.trips.push(Trip {
            res,
            n,
            from,
            to,
            total_ms,
            left_ms: total_ms,
            outbound,
            route,
        });
    }

    /// 走一刻，到站的卸货；成形时进料口再发车。
    pub fn arrive(
        &mut self,
        floor: &Floor,
        aisles: &mut Aisles,
        line: &mut Line,
        io: &mut dyn HallIo,
    ) {
        self.clock += 1;
        for trip in &mut self.trips {
            trip.left_ms = trip.left_ms.saturating_sub(TICK_MS);
            if trip.left_ms > 0 {
                continue;
            }
            if !trip.outbound {
                line.offer(trip.res, std::mem::take(&mut trip.n));
            } else if floor.ports.get(&trip.to) == Some(&PortKind::Out) {
                trip.n -= io.push(trip.to, trip.res, trip.n).min(trip.n);
            } else {
                // 口拆了：货退回待发，改走别的口。
                *line.ledger.delivered.entry(trip.res).or_default() += std::mem::take(&mut trip.n);
            }
        }
        self.trips.retain(|t| t.n > 0);
        if floor.interior.is_none() {
            return;
        }
        for port in floor.ports(PortKind::In) {
            if !self.due(port) {
                continue;
            }
            let room = |res| floor.room(res, &self.trips, &line.ledger);
            for (res, mut left) in io.pull(port, LOAD, &room) {
                while left > 0 {
                    let n = left.min(CART);
                    left -= n;
                    match floor.device(res, false, self.sent) {
                        Some(to) => self.send(floor, aisles, (res, n), (port, to), false),
                        None => line.offer(res, n),
                    }
                }
            }
        }
    }

    /// 把产出的货装车发往出料口；流体直接进口。
    pub fn dispatch(
        &mut self,
        floor: &Floor,
        aisles: &mut Aisles,
        line: &mut Line,
        io: &mut dyn HallIo,
    ) {
        for port in floor.ports(PortKind::Out) {
            let ready: Vec<(Res, u64)> = line
                .ledger
                .delivered
                .iter()
                .map(|(&r, &n)| (r, n))
                .collect();
            let queued = self.trips.iter().any(|t| t.to == port && t.left_ms == 0);
            let mut idle = !queued && self.due(port);
            for (res, n) in ready {
                if matches!(res, Res::Fluid(_)) {
                    let put = io.push(port, res, n);
                    line.collect(res, put);
                } else if idle && io.takes(port, res) {
                    idle = false;
                    let mut left = n.min(LOAD);
                    line.collect(res, left);
                    while left > 0 {
                        let n = left.min(CART);
                        left -= n;
                        let from = floor.device(res, true, self.sent).unwrap_or(port);
                        self.send(floor, aisles, (res, n), (from, port), true);
                    }
                }
            }
        }
    }

    /// 路上的全部货。
    pub fn goods(&self) -> Stock {
        let mut out = Stock::new();
        for t in &self.trips {
            *out.entry(t.res).or_default() += t.n;
        }
        out
    }
}

impl PlantSite {
    /// 某间厂房里正在路上的货，按发车先后；没有这个终端时为空。
    pub fn trips(&self, terminal: BlockPos) -> &[Trip] {
        let hall = self.halls.get(&terminal);
        hall.map_or(&[], |h| h.haul.trips.as_slice())
    }

    /// 全部在途货，连同车平走的高度：贴着顶棚，但不高出两头太多。
    pub fn carts(&self) -> impl Iterator<Item = (&Trip, Coord)> + '_ {
        self.halls.values().flat_map(|hall| {
            hall.haul.trips.iter().map(|trip| {
                let high = trip.from.y.max(trip.to.y);
                let device = if trip.outbound { trip.from } else { trip.to };
                let column = hall.formed.as_ref();
                let column = column.map_or(&[][..], |f| f.interior.column(device.x, device.z));
                let run = column
                    .iter()
                    .find(|&&(lo, hi)| (lo..=hi).contains(&device.y));
                let roof = run.map_or(high, |&(_, hi)| hi);
                (trip, roof.min(high + coord(RISE)).max(high))
            })
        })
    }
}
