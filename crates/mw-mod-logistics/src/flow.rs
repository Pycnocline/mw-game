//! 系统里的流体步：只处理能流动的线，同步维护在途总量。
use crate::system::FluidLinkEntry;
use crate::LogisticsSystem;
use mw_logistics::client::FluidLink;
use mw_logistics::fluid::{FluidLineState, TICK_MS};
use mw_logistics::links::FluidSchedule;

/// 流体线的调度表。它的时钟只在流体步前进，与命令发生的时刻无关。
#[derive(Default)]
pub(crate) struct Flow {
    schedule: FluidSchedule,
    clock_ms: u64,
    /// 全部流体线的在途总量（毫升）。
    pub in_transit: u64,
}

impl Flow {
    /// 一条线截至最近一个流体步的存档状态。
    pub fn capture(&self, id: usize, entry: &FluidLinkEntry) -> FluidLineState {
        self.schedule.capture(id, &entry.link.line)
    }
}

impl AsRef<FluidLink> for FluidLinkEntry {
    fn as_ref(&self) -> &FluidLink {
        &self.link
    }
}

impl AsMut<FluidLink> for FluidLinkEntry {
    fn as_mut(&mut self) -> &mut FluidLink {
        &mut self.link
    }
}

impl LogisticsSystem {
    // 读档时重建，之后随命令和流体步维护。避免每次发命令都遍历空管。
    pub(super) fn rebuild_fluid_index(&mut self) {
        self.fluid_sources = self.fluid_links.iter().map(|e| e.src_pos).collect();
        self.flow.in_transit = self
            .fluid_links
            .iter()
            .map(|e| u64::from(e.link.line.in_transit()))
            .sum();
        self.fluid_running = self.has_fluid_work();
    }

    /// 取出一条流体线，其余线照旧休眠或排队。
    pub(super) fn take_fluid_link(&mut self, i: usize) -> FluidLinkEntry {
        self.flow.schedule.remove(i);
        let old = self.fluid_links.remove(i);
        if self.fluid_links.iter().all(|e| e.src_pos != old.src_pos) {
            self.fluid_sources.remove(&old.src_pos);
        }
        old
    }

    pub(super) fn has_fluid_work(&self) -> bool {
        self.flow.in_transit > 0
            || self.fluid_links.iter().any(|e| {
                let src = e.link.src.read().unwrap_or_else(|e| e.into_inner());
                src.amount() > 0
            })
    }

    /// 走一个流体步，返回有没有液体移动。
    pub(super) fn fluid_tick(&mut self) -> bool {
        let position = |v: &[u32]| {
            v.iter()
                .enumerate()
                .map(|(i, &n)| i as u64 * u64::from(n))
                .sum::<u64>()
        };
        let Flow {
            schedule,
            clock_ms,
            in_transit,
        } = &mut self.flow;
        let seen = *clock_ms;
        schedule.extend(&self.fluid_links, |_| seen);
        *clock_ms += TICK_MS;
        let changes = &mut self.changes;
        let mut moved = false;
        schedule.advance(&mut self.fluid_links, *clock_ms, |_, e, dt| {
            let line = &mut e.link.line;
            let mut src = e.link.src.write().unwrap_or_else(|e| e.into_inner());
            let mut dst = e.link.dst.write().unwrap_or_else(|e| e.into_inner());
            // 内部只向下游移动，即使端点没变也能从位置加权和识别移动。
            let before = (src.amount(), dst.amount(), position(line.volumes()));
            *in_transit -= u64::from(line.in_transit());
            let settled = line.advance(dt, &mut src, &mut dst);
            *in_transit += u64::from(line.in_transit());
            if before.0 != src.amount() {
                changes.tanks.insert(e.src_pos);
            }
            if before.1 != dst.amount() {
                changes.tanks.insert(e.dst_pos);
            }
            moved |= before != (src.amount(), dst.amount(), position(line.volumes()));
            settled
        });
        if moved {
            self.fluid_running = self.has_fluid_work();
            self.changes.fluid_moved = true;
        }
        moved
    }
}

#[cfg(test)]
mod tests;
