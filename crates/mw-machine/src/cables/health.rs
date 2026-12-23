//! 一个车间缺不缺电：计量表所在电网的需求、缺口和被甩到的档位。
//!
//! 只在查看时现算，不进存档，也不参与求解。频率只是把缺口换个好认的样子：
//! 不缺电是 50.00 Hz，全缺是 48.00 Hz。

use crate::{Factory, Machine, PowerClass};
use mw_power::{TermStatus, Wait};
use mw_world::BlockPos;

/// 不缺电时的频率，单位 0.01 Hz。
const NOMINAL: u64 = 5000;
/// 全部缺电时比额定低多少，单位 0.01 Hz。
const SPAN: u64 = 200;

/// 一张电网此刻的供需。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GridHealth {
    /// 想干活的机器一共要多少功率（单位/秒）。
    pub demand: u64,
    /// 其中因为缺电没拿到的部分。
    pub short: u64,
    /// 缺电波及到的最靠前的档位；不缺电为 `None`。
    pub shed: Option<PowerClass>,
}

impl GridHealth {
    /// 频率，单位 0.01 Hz，取 4800 到 5000。
    pub fn frequency(&self) -> u64 {
        if self.demand == 0 {
            return NOMINAL;
        }
        let drop =
            u128::from(SPAN) * u128::from(self.short.min(self.demand)) / u128::from(self.demand);
        NOMINAL - drop as u64
    }
}

fn lacks_power(wait: Wait) -> bool {
    matches!(
        wait,
        Wait::SourceShort | Wait::Link(_) | Wait::NoPath | Wait::Status(TermStatus::NoSupply)
    )
}

/// 这台机器现在想要的功率和其中缺着的部分。
///
/// 供电按整批给，在做的批次排在新批次前面：缺电时只要还有能开没开上的批次，
/// 缺的就是它们；否则缺的是在做的这些。
fn wanted(m: &Machine) -> (u64, u64) {
    let running: u64 = m.batches.iter().map(|b| b.mode.power).sum();
    let waiting = match (m.startable(), m.candidate()) {
        (Ok(n), Some((mode, _))) if !m.is_blocked() => n.saturating_mul(mode.power),
        _ => 0,
    };
    let short = match (lacks_power(m.last_wait), waiting) {
        (false, _) => 0,
        (true, 0) => running,
        (true, more) => more,
    };
    (running.saturating_add(waiting), short)
}

fn root(parent: &mut [usize], mut x: usize) -> usize {
    while parent[x] != x {
        parent[x] = parent[parent[x]];
        x = parent[x];
    }
    x
}

impl Factory {
    /// `pos` 处计量表所在电网的供需；那里没有计量表为 `None`。
    pub fn grid_health(&self, pos: BlockPos) -> Option<GridHealth> {
        if !self.cables.is_meter_at(pos) {
            return None;
        }
        let mut health = GridHealth::default();
        let Some(meter) = self.cable_node(pos) else {
            return Some(health);
        };
        let grid = self.plant.grid();
        let (spec, topology) = (grid.spec(), grid.topology());
        let mut parent: Vec<usize> = (0..spec.nodes).collect();
        for link in spec.links.iter().filter(|l| topology.link_usable(l)) {
            let (a, b) = (root(&mut parent, link.a), root(&mut parent, link.b));
            parent[a.max(b)] = a.min(b);
        }
        let home = root(&mut parent, meter);
        for p in self.machines.positions() {
            let Some(id) = self.machines.machine_at(p) else {
                continue;
            };
            let m = self.plant.machine(id);
            let node = m.port.node;
            if node >= spec.nodes || root(&mut parent, node) != home {
                continue;
            }
            let (power, short) = wanted(&m);
            health.demand = health.demand.saturating_add(power);
            if short > 0 {
                health.short = health.short.saturating_add(short);
                let class = m.turn.class;
                health.shed = Some(health.shed.map_or(class, |c| c.min(class)));
            }
        }
        Some(health)
    }
}
