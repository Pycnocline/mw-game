//! 电网里的解析炉客户端：全部解析炉合成一个客户端，功率在各自的能量口间均分。

use crate::resolver_parts::{ResolverIds, Role};
use crate::resolver_row::Row;
use mw_power::{Grid, LoadReq, Power, PowerClient};
use mw_world::BlockPos;
use std::collections::BTreeMap;
use std::sync::{Arc, RwLock};

/// 全部解析炉，宿主与电网客户端共用；按控制器位置排。
#[derive(Clone, Default)]
pub(crate) struct Resolvers {
    pub rows: Arc<RwLock<BTreeMap<BlockPos, Row>>>,
    pub ids: Arc<ResolverIds>,
}

/// 一座炉这一刻向各能量口申请的功率。
fn split(row: &Row, now: u64) -> Vec<LoadReq> {
    let Some(req) = PowerClient::requests(&row.unit, now).into_iter().next() else {
        return Vec::new();
    };
    let ports: Vec<_> = row
        .ports
        .iter()
        .filter(|p| matches!(p.role, Role::Power(_)))
        .filter_map(|p| p.port)
        .collect();
    let n = ports.len() as u64;
    ports
        .into_iter()
        .enumerate()
        .map(|(i, port)| LoadReq {
            id: i,
            port,
            min_tier: 0,
            demand: req.demand / n + u64::from((i as u64) < req.demand % n),
        })
        .collect()
}

impl PowerClient for Resolvers {
    fn refuel(&mut self, grid: &mut Grid, now_ms: u64) {
        let mut rows = self.rows.write().unwrap_or_else(|e| e.into_inner());
        for row in rows.values_mut() {
            for p in &mut row.ports {
                p.port = p.index.map(|i| grid.spec().stores[i].port);
            }
            row.service(now_ms, &self.ids);
        }
    }

    fn requests(&self, now_ms: u64) -> Vec<LoadReq> {
        let rows = self.rows.read().unwrap_or_else(|e| e.into_inner());
        rows.values().flat_map(|r| split(r, now_ms)).collect()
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
            let n = split(row, now_ms).len();
            let total: Power = granted.by_ref().take(n).sum();
            row.unit.step(now_ms, &[total]);
        }
    }
}
