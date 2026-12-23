//! 电网里的批量钻机客户端：全部钻机合成一个客户端，满额拿到电的钻机按时间整批出矿。

use crate::drill::DRILL_POWER;
use mw_oredist::bulk_drill::BulkDrill;
use mw_power::{Grid, LoadReq, Port, Power, PowerClient};
use mw_world::BlockPos;
use std::collections::BTreeMap;
use std::sync::{Arc, RwLock, RwLockWriteGuard};

/// 单机最多攒这么多件没搬走的矿石，攒满就停钻。
pub const DRILL_HOLD_MAX: u64 = 1_000_000_000;

/// 一台钻机与它在电网里的锚点。
#[derive(Clone)]
pub(crate) struct Row {
    pub tier: u8,
    pub items: Vec<u32>,
    pub weights: Vec<u32>,
    pub drill: BulkDrill,
    /// 与 `items` 同序，已产出还没搬走的件数。
    pub held: Vec<u64>,
    port: Port,
    now: u64,
    powered: bool,
    /// 电网里锚点储能的下标，端子登记前没有。
    pub index: Option<usize>,
    ready: bool,
    /// 旁边缺配套，停着。
    pub unserved: bool,
}

impl Row {
    pub fn new(
        tier: u8,
        items: Vec<u32>,
        weights: Vec<u32>,
        drill: BulkDrill,
        held: Vec<u64>,
        port: Port,
    ) -> Self {
        Self {
            tier,
            items,
            weights,
            drill,
            held,
            port,
            now: 0,
            powered: false,
            index: None,
            ready: false,
            unserved: false,
        }
    }

    fn room(&self) -> u64 {
        DRILL_HOLD_MAX.saturating_sub(self.held.iter().sum())
    }

    fn wants(&self) -> bool {
        self.ready && !self.unserved && self.room() > 0
    }

    /// 拿满了电，也还有地方放矿。
    pub fn is_drilling(&self) -> bool {
        self.powered && self.wants()
    }

    fn demand(&self) -> Power {
        DRILL_POWER[usize::from(self.tier - 1)]
    }

    /// 按已知的供电状态走到 `now`。
    pub fn advance_to(&mut self, now: u64) {
        let dt = now.saturating_sub(self.now);
        self.now = now.max(self.now);
        if self.powered {
            let room = self.room();
            for (h, n) in self.held.iter_mut().zip(self.drill.advance(dt, room)) {
                *h += n;
            }
        }
    }
}

/// 全部钻机，宿主与电网客户端共用。
#[derive(Clone, Default)]
pub(crate) struct DrillClient {
    rows: Arc<RwLock<BTreeMap<BlockPos, Row>>>,
}

impl DrillClient {
    pub fn rows(&self) -> RwLockWriteGuard<'_, BTreeMap<BlockPos, Row>> {
        self.rows.write().unwrap_or_else(|e| e.into_inner())
    }
}

impl PowerClient for DrillClient {
    fn refuel(&mut self, grid: &mut Grid, _now_ms: u64) {
        for row in self.rows().values_mut() {
            row.ready = match row.index {
                Some(i) => {
                    row.port = grid.spec().stores[i].port;
                    true
                }
                None => false,
            };
        }
    }

    fn requests(&self, _now_ms: u64) -> Vec<LoadReq> {
        self.rows()
            .values()
            .filter(|r| r.wants())
            .map(|r| LoadReq {
                id: 0,
                port: r.port,
                min_tier: 0,
                demand: r.demand(),
            })
            .collect()
    }

    fn next_event_ms(&self, _now_ms: u64) -> Option<u64> {
        None
    }

    fn step(&mut self, now_ms: u64, granted: &[Power]) {
        let mut granted = granted.iter();
        for row in self.rows().values_mut() {
            // 授电与 `requests` 同序；没申请电的按没拿到结算。
            let wanted = row.wants();
            row.advance_to(now_ms);
            let got = if wanted { granted.next() } else { None };
            row.powered = got.is_some_and(|g| *g >= row.demand());
        }
    }
}
