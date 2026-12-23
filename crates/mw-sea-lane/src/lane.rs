//! 码头登记、结航线和整体推进。

use std::collections::BTreeMap;

use crate::port::{put, take, total, Port, Pos, Stock, YARD};
use crate::ship::{Phase, Ship};
use crate::TICK_MS;

/// 两座码头至少隔多少格才能结航线（暂定）。
pub const MIN_LENGTH: i64 = 64;
/// 船走一格要多少毫秒（暂定，每秒 16 格）。
const MS_PER_BLOCK_X16: u64 = 1_000;

/// 结不成航线的原因。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LinkError {
    /// 其中一头不是码头。
    NotAPort,
    /// 其中一头已经在别的航线上。
    Taken,
    /// 两座码头挨得太近，或是同一座。
    TooClose,
}

/// 一条航线：两头的码头和来回跑的船。
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Lane {
    pub ends: [Pos; 2],
    pub ship: Ship,
}

/// 船的位置，供画面插值。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Voyage {
    /// 靠着或刚离开的码头。
    pub from: Pos,
    /// 对岸的码头。
    pub to: Pos,
    /// 全程要走的游戏时间。
    pub total_ms: u64,
    /// 还要走多久；靠岸时为 `None`。
    pub left_ms: Option<u64>,
    /// 船上装了多少件。
    pub loaded: u64,
}

/// 全部码头和航线。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Lanes {
    pub(crate) ports: BTreeMap<Pos, Port>,
    pub(crate) lanes: Vec<Lane>,
    /// 不满一刻的零头，毫秒。
    pub(crate) rest: u64,
}

impl Lanes {
    /// 登记或更新一座码头的岸桥台数。
    pub fn set_port(&mut self, at: Pos, cranes: u32) {
        self.ports.entry(at).or_default().cranes = cranes;
    }

    /// 拆掉一座码头，返回堆场里的货；它所在的航线散掉，船上的货也一并退回。
    pub fn remove_port(&mut self, at: Pos) -> Stock {
        self.unlink(at);
        let Some(port) = self.ports.remove(&at) else {
            return Stock::new();
        };
        let mut back = port.outbound;
        for (item, n) in port.inbound {
            put(&mut back, item, n);
        }
        back
    }

    /// 把两座码头结成航线，船先停在 `a`。
    pub fn link(&mut self, a: Pos, b: Pos) -> Result<(), LinkError> {
        if !self.ports.contains_key(&a) || !self.ports.contains_key(&b) {
            return Err(LinkError::NotAPort);
        }
        if length_squared(a, b) < i128::from(MIN_LENGTH).pow(2) {
            return Err(LinkError::TooClose);
        }
        if self.partner(a).is_some() || self.partner(b).is_some() {
            return Err(LinkError::Taken);
        }
        self.lanes.push(Lane {
            ends: [a, b],
            ship: Ship::new(),
        });
        self.lanes.sort_by_key(|l| l.ends);
        Ok(())
    }

    /// 散掉 `at` 所在的航线；船上的货卸进 `at` 的到货堆场，堆满了也收下，不丢货。
    pub fn unlink(&mut self, at: Pos) {
        let Some(i) = self.lanes.iter().position(|l| l.ends.contains(&at)) else {
            return;
        };
        let hold = self.lanes.remove(i).ship.hold;
        let port = self.ports.entry(at).or_default();
        for (item, n) in hold {
            put(&mut port.inbound, item, n);
        }
    }

    /// 全部码头，按坐标排序。
    pub fn ports(&self) -> impl Iterator<Item = Pos> + '_ {
        self.ports.keys().copied()
    }

    /// 发货堆场还能放多少件；不是码头为 0。
    pub fn room(&self, at: Pos) -> u64 {
        let port = self.ports.get(&at);
        port.map_or(0, |p| YARD - total(&p.outbound).min(YARD))
    }

    /// 到货堆场是不是满了。
    pub fn yard_full(&self, at: Pos) -> bool {
        self.ports
            .get(&at)
            .is_some_and(|p| total(&p.inbound) >= YARD)
    }

    /// `at` 对岸的码头。
    pub fn partner(&self, at: Pos) -> Option<Pos> {
        let lane = self.lanes.iter().find(|l| l.ends.contains(&at))?;
        lane.ends.into_iter().find(|p| *p != at)
    }

    /// 往发货堆场放货，返回收下的件数；不是码头或堆满时收不下。
    pub fn deliver(&mut self, at: Pos, item: u32, n: u64) -> u64 {
        let Some(port) = self.ports.get_mut(&at) else {
            return 0;
        };
        let got = n.min(YARD - total(&port.outbound).min(YARD));
        put(&mut port.outbound, item, got);
        got
    }

    /// 从到货堆场取至多 `n` 件，返回取到的件数。
    pub fn collect(&mut self, at: Pos, item: u32, n: u64) -> u64 {
        let port = self.ports.get_mut(&at);
        port.map_or(0, |p| take(&mut p.inbound, item, n))
    }

    /// 某座码头的发货堆场和到货堆场。
    pub fn yards(&self, at: Pos) -> Option<(&Stock, &Stock)> {
        self.ports.get(&at).map(|p| (&p.outbound, &p.inbound))
    }

    /// 某座码头所在航线的船。
    pub fn voyage(&self, at: Pos) -> Option<Voyage> {
        let lane = self.lanes.iter().find(|l| l.ends.contains(&at))?;
        Some(lane.view())
    }

    /// 某座码头的岸桥此刻有没有在吊箱子。
    pub fn lifting(&self, at: Pos) -> bool {
        let mut lanes = self.lanes.iter();
        lanes.any(|l| l.ends[usize::from(l.ship.at)] == at && l.ship.lifting())
    }

    /// 全部船，按航线排序。
    pub fn voyages(&self) -> impl Iterator<Item = Voyage> + '_ {
        self.lanes.iter().map(Lane::view)
    }

    /// 按游戏时间推进。
    pub fn advance(&mut self, ms: u64) {
        self.rest += ms;
        let ticks = self.rest / TICK_MS;
        self.rest %= TICK_MS;
        for _ in 0..ticks {
            for lane in &mut self.lanes {
                let i = usize::from(lane.ship.at);
                let (here, there) = (lane.ends[i], lane.ends[1 - i]);
                let sail = lane.ticks();
                // 航线两头总是登记过的码头：拆码头会先散航线。
                let Some(mut port) = self.ports.remove(&here) else {
                    continue;
                };
                if let Some(far) = self.ports.get(&there) {
                    lane.ship.tick(&mut port, far, sail);
                }
                self.ports.insert(here, port);
            }
        }
    }
}

impl Lane {
    /// 走完全程的刻数，至少一刻。
    pub fn ticks(&self) -> u64 {
        let blocks = length_squared(self.ends[0], self.ends[1]).isqrt() as u64;
        (blocks * MS_PER_BLOCK_X16 / 16).div_ceil(TICK_MS).max(1)
    }

    fn view(&self) -> Voyage {
        let i = usize::from(self.ship.at);
        Voyage {
            from: self.ends[i],
            to: self.ends[1 - i],
            total_ms: self.ticks() * TICK_MS,
            left_ms: match self.ship.phase {
                Phase::Sail { left } => Some(left * TICK_MS),
                _ => None,
            },
            loaded: total(&self.ship.hold),
        }
    }
}

/// 水平距离的平方；坐标可以很远，用宽整数算。
fn length_squared(a: Pos, b: Pos) -> i128 {
    let d = |i: usize| i128::from(a[i]) - i128::from(b[i]);
    d(0) * d(0) + d(2) * d(2)
}
