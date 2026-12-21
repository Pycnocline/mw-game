//! 电网里的收集器客户端：全部收集单元合成一个客户端，每次求解前换最新端口，推进时分发授电。

use mw_endgame_grid::CollectorUnit;
use mw_power::{Grid, LoadReq, Power, PowerClient};
use mw_world::BlockPos;
use std::collections::BTreeMap;
use std::sync::{Arc, RwLock};

/// 单元里最多攒这么多份没搬走的微粒，攒满就不再申请电（输出缓冲满了的背压）。
pub const HOLD_MAX: u64 = 64;

/// 一个收集单元与它在电网里的锚点。
pub(crate) struct Row {
    pub unit: CollectorUnit,
    /// 电网里锚点储能的下标，端子登记前没有。
    pub index: Option<usize>,
    /// 已经读到最新端口，可以申请电。
    pub ready: bool,
}

impl Row {
    fn wants(&self) -> bool {
        self.ready && self.unit.made() < HOLD_MAX
    }
}

/// 全部收集器，宿主与电网客户端共用。
#[derive(Clone, Default)]
pub(crate) struct Collectors {
    pub rows: Arc<RwLock<BTreeMap<BlockPos, Row>>>,
}

impl PowerClient for Collectors {
    fn refuel(&mut self, grid: &mut Grid, _now_ms: u64) {
        let mut rows = self.rows.write().unwrap_or_else(|e| e.into_inner());
        for row in rows.values_mut() {
            row.ready = match row.index {
                Some(i) => {
                    row.unit.set_port(grid.spec().stores[i].port);
                    true
                }
                None => false,
            };
        }
    }

    fn requests(&self, now_ms: u64) -> Vec<LoadReq> {
        let rows = self.rows.read().unwrap_or_else(|e| e.into_inner());
        rows.values()
            .filter(|r| r.wants())
            .flat_map(|r| r.unit.requests(now_ms))
            .collect()
    }

    fn next_event_ms(&self, now_ms: u64) -> Option<u64> {
        let rows = self.rows.read().unwrap_or_else(|e| e.into_inner());
        rows.values()
            .filter(|r| r.ready)
            .filter_map(|r| r.unit.next_event_ms(now_ms))
            .min()
    }

    fn step(&mut self, now_ms: u64, granted: &[Power]) {
        let mut rows = self.rows.write().unwrap_or_else(|e| e.into_inner());
        let mut granted = granted.iter();
        for row in rows.values_mut().filter(|r| r.ready) {
            // 不申请电的单元也要走到现在，按“没拿到电”结算。
            if row.wants() {
                let g: Vec<Power> = granted.next().copied().into_iter().collect();
                row.unit.step(now_ms, &g);
            } else {
                row.unit.step(now_ms, &[]);
            }
        }
    }
}
