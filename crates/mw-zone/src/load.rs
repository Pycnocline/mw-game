//! 忙闲与“慢在哪里”。只读，不影响调度。

use crate::scheduler::Scheduler;
use crate::{ZoneId, TICK_MS};

/// 忙闲统计的窗口长度，单位为刻。
pub const WINDOW_TICKS: u64 = 20;

/// 慢在哪里。调度器只给出 `None`、`Capacity`、`Slots`、`Boundary`，其余由调用方判断，
/// 列在这里是为了各类网络用同一套说法。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Limit {
    /// 不慢。
    #[default]
    None,
    /// 本区算力满。
    Capacity,
    /// 调度位满。
    Slots,
    /// 边界口占满。
    Boundary,
    /// 对方分区断开。
    Disconnected,
    /// 供电不足。
    Power,
    /// 缺料。
    Material,
    /// 下游满。
    Downstream,
}

/// 一个分区最近 [`WINDOW_TICKS`] 刻的情况。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Load {
    /// 本区算力花在自己和借给别人的份数。
    pub used: u64,
    /// 本区算力在整个窗口里的份数。
    pub available: u64,
    /// 正在排队的请求数。
    pub queued: usize,
    /// 排队最久的请求等了多久。
    pub oldest_wait_ms: u64,
    /// 窗口里借入的份数。
    pub borrowed: u64,
    /// 窗口里借出的份数。
    pub lent: u64,
    /// 最近一刻慢在哪里。
    pub limit: Limit,
}

#[derive(Clone, Copy, Default)]
struct Slot {
    tick: u64,
    own: u32,
    lent: u32,
    borrowed: u32,
}

/// 按刻号覆盖的环形计数，闲置的刻不用补零。不进存档。
#[derive(Clone, Default)]
pub(crate) struct Meter([Slot; WINDOW_TICKS as usize]);

impl Meter {
    fn slot(&mut self, tick: u64) -> &mut Slot {
        let slot = &mut self.0[(tick % WINDOW_TICKS) as usize];
        if slot.tick != tick {
            *slot = Slot {
                tick,
                ..Slot::default()
            };
        }
        slot
    }

    pub(crate) fn own(&mut self, tick: u64, n: u32) {
        self.slot(tick).own += n;
    }

    pub(crate) fn lent(&mut self, tick: u64, n: u32) {
        self.slot(tick).lent += n;
    }

    pub(crate) fn borrowed(&mut self, tick: u64, n: u32) {
        self.slot(tick).borrowed += n;
    }
}

impl Scheduler {
    /// 分区的忙闲。分区不存在时返回 `None`。
    pub fn load(&self, id: ZoneId) -> Option<Load> {
        let zone = self.zones.get(&id)?;
        let mut load = Load {
            available: u64::from(zone.cap.units) * WINDOW_TICKS,
            queued: zone.queued,
            ..Load::default()
        };
        for slot in &zone.meter.0 {
            if slot.tick + WINDOW_TICKS > self.tick {
                load.used += u64::from(slot.own) + u64::from(slot.lent);
                load.lent += u64::from(slot.lent);
                load.borrowed += u64::from(slot.borrowed);
            }
        }
        // 窗口中途调小过容量时，旧刻的花费可能超过按现容量算的可用量。
        load.used = load.used.min(load.available);
        let oldest = zone
            .queues
            .iter()
            .flat_map(|q| [q.ready.front(), q.blocked.front()])
            .flatten()
            .map(|item| item.since)
            .min();
        load.oldest_wait_ms = oldest.map_or(0, |since| (self.tick - since) * TICK_MS);
        load.limit = match (zone.queued, zone.workable()) {
            (0, _) => Limit::None,
            (_, false) => Limit::Slots,
            _ if zone.cap.units == 0 && self.next_event_ms().is_none() => Limit::Capacity,
            _ => zone.limit,
        };
        Some(load)
    }
}
