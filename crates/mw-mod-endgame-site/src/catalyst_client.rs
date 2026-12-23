//! 电网里的催化熔炉客户端：全部熔炉合成一个客户端，每座从自己的能量口取电。

use crate::catalyst_row::{CatalystIds, Row};
use mw_power::{Grid, LoadReq, Power, PowerClient};
use mw_world::BlockPos;
use std::collections::BTreeMap;
use std::sync::{Arc, RwLock};

/// 全部熔炉，宿主与电网客户端共用；按控制器位置排。
#[derive(Clone, Default)]
pub(crate) struct Forges {
    pub rows: Arc<RwLock<BTreeMap<BlockPos, Row>>>,
    pub ids: Arc<CatalystIds>,
}

fn request(row: &Row, now: u64) -> Option<LoadReq> {
    let mut req = row.unit.requests(now).into_iter().next()?;
    req.port = row.port?;
    Some(req)
}

impl PowerClient for Forges {
    fn refuel(&mut self, grid: &mut Grid, now_ms: u64) {
        let mut rows = self.rows.write().unwrap_or_else(|e| e.into_inner());
        for row in rows.values_mut() {
            row.port = row.index.map(|i| grid.spec().stores[i].port);
            row.service(now_ms, &self.ids);
        }
    }

    fn requests(&self, now_ms: u64) -> Vec<LoadReq> {
        let rows = self.rows.read().unwrap_or_else(|e| e.into_inner());
        rows.values().filter_map(|r| request(r, now_ms)).collect()
    }

    fn next_event_ms(&self, now_ms: u64) -> Option<u64> {
        let rows = self.rows.read().unwrap_or_else(|e| e.into_inner());
        rows.values()
            .filter_map(|r| r.unit.next_event_ms(now_ms))
            .min()
    }

    fn step(&mut self, now_ms: u64, granted: &[Power]) {
        let mut rows = self.rows.write().unwrap_or_else(|e| e.into_inner());
        let mut granted = granted.iter();
        for row in rows.values_mut() {
            let mine = request(row, now_ms).and_then(|_| granted.next().copied());
            row.unit.step(now_ms, &[mine.unwrap_or(0)]);
        }
    }
}
