//! 工厂与信号电路的交换：贴在机器、箱子、储罐上的信号件送进电路，开关件听电路的。
//!
//! 两边互不调用，只递带时刻的消息，提前量是一拍（[`mw_circuit::LINK_MS`]）。宿主每次推进固定做两件事：
//! 电路推进后把 [`mw_circuit::Output::ports`] 交给 [`FactoryState::feed_circuit`]，
//! 工厂推进后把 [`FactoryState::take_circuit_links`] 写进电路。单次推进不超过一拍时，先后和步长不影响结果。
//!
//! 工厂钟与世界钟可能不是同一个数（世界先开了一阵才有工厂，或单机存档拿去开服），消息里一律用世界时刻，
//! 由本模块按 [`FactoryState::align_circuit`] 记下的差换算。

use crate::FactoryState;
use mw_circuit::{Cell, PortInput, Site, LINK_MS};
use mw_mod_logistics::site::CoverLinks;
use mw_world::BlockPos;
use std::collections::BTreeSet;

/// 工厂要送进电路的一批变化。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CircuitLinks(CoverLinks);

fn cell(p: BlockPos) -> Cell {
    [p.x, p.y, p.z]
}

impl CircuitLinks {
    /// 写进同一维度的电路。
    pub fn apply(self, site: &mut Site) {
        let mut fresh = BTreeSet::new();
        for (pos, outs, ins) in self.0.faces {
            if site.set_port(cell(pos), outs, ins) {
                fresh.insert(cell(pos));
            }
        }
        for (at_ms, (pos, face), level) in self.0.levels {
            // 面有增减的格从 0 开始，立刻补上现有强度。
            if fresh.contains(&cell(pos)) {
                site.drive_port(cell(pos), face, level, 0);
            }
            site.drive_port(cell(pos), face, level, at_ms);
        }
    }
}

impl FactoryState {
    /// 记下工厂此刻对应的世界时刻 `world_ms`。之后两个钟同步前进，不用再记。
    pub fn align_circuit(&mut self, world_ms: u64) {
        self.circuit_ahead = self.industry.now_ms() as i64 - world_ms as i64;
    }

    /// 开始与 `site` 交换信号，`world_ms` 同 [`Self::align_circuit`]。开局、读档后各调用一次：
    /// 两边都重报现状，`site` 里多出来的端口撤掉。
    pub fn join_circuit(&mut self, site: &mut Site, world_ms: u64) {
        self.align_circuit(world_ms);
        let now = self.industry.now_ms();
        let covers = &mut self.industry.covers;
        for at in site.port_cells() {
            if !covers.has(BlockPos::new(at[0], at[1], at[2])) {
                site.set_port(at, 0, 0);
            }
        }
        let links = covers.open_links(now);
        self.in_world_time(links).apply(site);
        site.resend_ports();
    }

    /// 工厂比电路走得远（崩溃重放之后）时，那段时间里收下的读数要作废，以电路重报的为准。
    /// 返回作废从哪个世界时刻算起，没有要作废的是 `None`。对接之前用，见 [`Self::unhear_circuit`]。
    pub fn stale_after(&self, site: &Site) -> Option<u64> {
        let latest = site.now_ms().unwrap_or(0) + LINK_MS;
        let covers = &self.industry.covers;
        let stale = covers.hears_after(latest.saturating_add_signed(self.circuit_ahead));
        stale.then_some(latest)
    }

    /// 作废晚于世界时刻 `latest_ms` 才生效的读数。它会改变之后的结果，写日志的宿主要先记下来。
    pub fn unhear_circuit(&mut self, latest_ms: u64) {
        let latest = latest_ms.saturating_add_signed(self.circuit_ahead);
        self.industry.covers.unhear_after(latest);
    }

    /// 工厂这边有没有变化要取。
    pub fn has_circuit_links(&self) -> bool {
        self.industry.covers.has_links()
    }

    /// 取走工厂这边的变化。
    pub fn take_circuit_links(&mut self) -> CircuitLinks {
        let links = self.industry.covers.take_links();
        self.in_world_time(links)
    }

    fn in_world_time(&self, mut links: CoverLinks) -> CircuitLinks {
        for (at_ms, ..) in &mut links.levels {
            *at_ms = at_ms.saturating_add_signed(-self.circuit_ahead);
        }
        CircuitLinks(links)
    }

    /// 收下电路在开关件那一面的读数，到时刻才生效。
    pub fn feed_circuit(&mut self, inputs: &[PortInput]) {
        let soon = self.industry.now_ms() + 1;
        for i in inputs {
            let pos = BlockPos::new(i.cell[0], i.cell[1], i.cell[2]);
            let at = i.at_ms.saturating_add_signed(self.circuit_ahead).max(soon);
            self.industry.covers.feed_link(at, pos, i.face, i.level);
        }
    }
}
