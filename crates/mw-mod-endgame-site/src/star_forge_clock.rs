//! 把全部恒星熔炉挂进电网时钟。
//!
//! 熔炉暂不耗电：挂成客户端只为按游戏时间推进。每个整秒和每批完工时刻结算一次。

use crate::star_forge_ids::StarForgeIds;
use crate::star_forge_row::Row;
use mw_power::{Grid, LoadReq, Power, PowerClient};
use mw_world::BlockPos;
use std::collections::BTreeMap;
use std::sync::{Arc, RwLock};

/// 全部恒星熔炉，宿主与电网客户端共用；按控制器位置排。
#[derive(Clone, Default)]
pub(crate) struct Forges {
    pub rows: Arc<RwLock<BTreeMap<BlockPos, Row>>>,
    pub ids: Arc<StarForgeIds>,
}

impl PowerClient for Forges {
    fn refuel(&mut self, _grid: &mut Grid, now_ms: u64) {
        let mut rows = self.rows.write().unwrap_or_else(|e| e.into_inner());
        rows.values_mut()
            .for_each(|row| row.service(now_ms, &self.ids));
    }

    fn requests(&self, _now_ms: u64) -> Vec<LoadReq> {
        Vec::new()
    }

    fn next_event_ms(&self, now_ms: u64) -> Option<u64> {
        let rows = self.rows.read().unwrap_or_else(|e| e.into_inner());
        rows.values().map(|r| r.next_ms().max(now_ms + 1)).min()
    }

    fn step(&mut self, now_ms: u64, _granted: &[Power]) {
        let mut rows = self.rows.write().unwrap_or_else(|e| e.into_inner());
        rows.values_mut()
            .for_each(|row| row.service(now_ms, &self.ids));
    }
}
