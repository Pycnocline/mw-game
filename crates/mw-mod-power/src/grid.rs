//! 固定试验电网。供电支路和用电支路经同一母线连接，容量在两个方向共用。

use mw_power::{
    FlowAllocator, Grid, GridSpec, Link, LinkKind, LoadReq, Port, Power, PowerClient, Source,
    SourceKind,
};
use mw_power_opt::OptAllocator;

use super::Strategy;

pub(crate) const SOURCES: usize = 20;
pub(crate) const LOADS: usize = 200;
const LINKS: usize = 50;
pub(crate) const RATING: u8 = 30;

fn port(node: usize, seq: usize) -> Port {
    Port {
        node,
        tier: 1,
        width: 1,
        seq: seq as u32,
    }
}

pub(crate) fn grid() -> Grid {
    Grid::new(GridSpec {
        nodes: LINKS + 1,
        links: (1..=LINKS)
            .map(|node| Link {
                a: 0,
                b: node,
                kind: LinkKind::Cable { rated_tier: 1 },
                capacity: Power::from(RATING),
            })
            .collect(),
        sources: (0..SOURCES)
            .map(|i| Source {
                port: port(i + 1, i),
                kind: SourceKind::Free,
                priority: 0,
                max_output: Power::from(RATING),
            })
            .collect(),
        stores: vec![],
    })
}

/// 整批供电。未供足的负载等待下一次分配，供电量按整毫秒积分。
pub(crate) struct Consumers {
    pub demand: [u8; LOADS],
    pub granted: Power,
    pub settled_ms: u64,
    pub delivered: u128,
}

impl Consumers {
    pub fn settle(&mut self, now: u64) {
        let elapsed = now - self.settled_ms;
        self.delivered += u128::from(self.granted) * u128::from(elapsed);
        self.settled_ms = now;
    }

    // 供给与需求只能在命令时刻改变。两次命令之间没有燃料或蓄电池事件，
    // 因此保持上一次分配，推进时只结算实际获得的电量。
    pub fn dispatch(&mut self, grid: &Grid, strategy: Strategy, now: u64) {
        let requests = self.requests(now);
        let allocation = match strategy {
            Strategy::Flow => grid.allocate(&FlowAllocator, &requests),
            Strategy::Opt => grid.allocate(&OptAllocator::default(), &requests),
        };
        let grants: Vec<_> = allocation.loads.iter().map(|r| r.granted).collect();
        self.step(now, &grants);
    }
}

impl PowerClient for Consumers {
    fn requests(&self, _: u64) -> Vec<LoadReq> {
        self.demand
            .iter()
            .enumerate()
            .filter(|(_, n)| **n > 0)
            .map(|(id, &demand)| LoadReq {
                id,
                port: port(SOURCES + 1 + id % (LINKS - SOURCES), SOURCES + id),
                min_tier: 1,
                demand: demand.into(),
            })
            .collect()
    }

    fn next_event_ms(&self, _: u64) -> Option<u64> {
        None
    }

    fn step(&mut self, now_ms: u64, granted: &[Power]) {
        self.settle(now_ms);
        self.granted = granted.iter().sum();
    }
}
