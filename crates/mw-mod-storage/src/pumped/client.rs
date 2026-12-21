//! 电网客户端：每次求解前把进水缓冲抽进水库，再把出水缓冲补满。

use super::row::{drain, pump, Row};
use mw_power::{rated_power, Grid, LoadReq, Power, PowerClient};
use mw_world::BlockPos;
use std::collections::BTreeMap;
use std::sync::{Arc, RwLock};

/// 缓冲容量：一秒的额定量，毫单位。
pub(super) fn buffer_mu(tier: u8) -> u64 {
    rated_power(tier) * 1000
}

/// 全部站点，宿主与电网客户端共用。
#[derive(Clone, Default)]
pub(super) struct Rows(pub Arc<RwLock<BTreeMap<BlockPos, Row>>>);

impl PowerClient for Rows {
    fn refuel(&mut self, grid: &mut Grid, _now_ms: u64) {
        let mut rows = self.0.write().unwrap_or_else(|e| e.into_inner());
        for row in rows.values_mut() {
            if let Some(unit) = row.pumps.first().map(|p| p.unit) {
                row.inbox = pump(&mut row.station, unit, row.inbox);
            }
            for p in &row.pumps {
                let held = grid.stored(p.index);
                if held > 0 {
                    let left = pump(&mut row.station, p.unit, held);
                    grid.set_stored(p.index, left);
                }
            }
            for t in &row.turbines {
                let need = buffer_mu(t.unit.tier).saturating_sub(grid.fuel(t.index));
                let spare = need.min(row.outbox);
                row.outbox -= spare;
                let add = spare + drain(&mut row.station, t.unit, need - spare);
                if add > 0 {
                    grid.add_fuel(t.index, add);
                }
            }
        }
    }

    fn requests(&self, _now_ms: u64) -> Vec<LoadReq> {
        Vec::new()
    }

    fn next_event_ms(&self, _now_ms: u64) -> Option<u64> {
        None
    }

    fn step(&mut self, _now_ms: u64, _granted: &[Power]) {}
}
