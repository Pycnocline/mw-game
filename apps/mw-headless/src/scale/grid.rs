//! 所有负载按同一顺序申请整批功率。单网共用一条母线，多网每台电源独立接线。
//! 每个单元有四条支线，每条支线供八台设备。同步拆去每个单元的一条支线，再重接。
use mw_power::{Allocation, Grid, GridSpec, Link, LinkKind, LoadReq, Port, Source, SourceKind};

pub(super) const GROUPS: usize = 16;
const BRANCHES: usize = 4;
const PER_BRANCH: usize = 8;
const DEMAND: u64 = 10;
const RATING: u64 = DEMAND * PER_BRANCH as u64;
const FUEL: u64 = 10_000_000;
pub(super) const DEVICES: usize = GROUPS * BRANCHES * PER_BRANCH;

pub(super) struct Bus {
    grid: Grid,
    requests: Vec<LoadReq>,
    allocation: Allocation,
    delivered: Vec<u64>,
}

fn port(node: usize, id: usize) -> Port {
    Port {
        node,
        seq: id as u32,
        tier: 4,
        width: 1,
    }
}
fn links(groups: usize, cut: Option<usize>) -> Vec<Link> {
    (0..groups * BRANCHES)
        .filter(|i| Some(i % BRANCHES) != cut)
        .map(|i| Link {
            a: 0,
            b: i + 1,
            kind: LinkKind::Cable { rated_tier: 4 },
            capacity: RATING,
        })
        .collect()
}

impl Bus {
    pub(super) fn build(groups: usize) -> Self {
        let sources = (0..groups)
            .map(|id| Source {
                port: port(0, id),
                kind: SourceKind::Fuel,
                priority: 0,
                max_output: RATING * BRANCHES as u64,
            })
            .collect();
        let mut grid = Grid::new(GridSpec {
            nodes: groups * BRANCHES + 1,
            links: links(groups, None),
            sources,
            stores: Vec::new(),
        });
        for i in 0..groups {
            grid.add_fuel(i, FUEL);
        }
        let requests: Vec<_> = (0..groups * BRANCHES * PER_BRANCH)
            .map(|id| LoadReq {
                id,
                port: port(1 + id / PER_BRANCH, groups + id),
                min_tier: 4,
                demand: DEMAND,
            })
            .collect();
        let allocation = grid.dispatch(&requests);
        let delivered = vec![0; requests.len()];
        Self {
            grid,
            requests,
            allocation,
            delivered,
        }
    }

    fn rewire(&mut self, round: u64) {
        let count = self.grid.spec().sources.len();
        let cut = if round % 2 == 0 {
            Some((round / 2) as usize % BRANCHES)
        } else {
            None
        };
        self.grid
            .set_network(count * BRANCHES + 1, links(count, cut));
        self.allocation = self.grid.dispatch(&self.requests);
    }

    pub(super) fn advance(&mut self, round: Option<u64>, dt: u64) {
        if let Some(round) = round {
            self.rewire(round);
        }
        // 每台电源的燃料多于全程额定输出，不存在时间片内燃料耗尽的事件。
        self.grid.advance(&self.allocation, dt);
        for load in &self.allocation.loads {
            self.delivered[load.id] += load.granted * dt;
        }
    }

    pub(super) fn verify(&self, round: u64) -> Result<(), String> {
        let cut = if round % 2 == 0 {
            Some((round / 2) as usize % BRANCHES)
        } else {
            None
        };
        for load in &self.allocation.loads {
            let off = Some((load.id / PER_BRANCH) % BRANCHES) == cut;
            if load.granted != if off { 0 } else { DEMAND } {
                return Err(format!("第 {round} 段设备 {} 供电状态异常", load.id));
            }
        }
        if self.used() != self.delivered.iter().sum::<u64>() {
            return Err("电源消耗与设备收电不守恒".into());
        }
        Ok(())
    }
    pub(super) fn used(&self) -> u64 {
        (0..self.grid.spec().sources.len())
            .map(|i| FUEL - self.grid.fuel(i))
            .sum()
    }
    pub(super) fn readings(&self) -> impl Iterator<Item = u64> + '_ {
        self.delivered.iter().copied()
    }
}
