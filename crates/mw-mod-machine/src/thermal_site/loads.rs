//! 温控炉的电网负载端：把各炉的取电请求与推进交给工厂电网。

use super::Heater;
use mw_power::{LoadReq, Power, PowerClient};
use mw_world::BlockPos;
use std::collections::BTreeMap;
use std::sync::{Arc, RwLock};

#[derive(Default, Clone)]
pub(super) struct Loads(pub(super) Arc<RwLock<BTreeMap<BlockPos, Heater>>>);

impl PowerClient for Loads {
    fn requests(&self, now: u64) -> Vec<LoadReq> {
        let rows = self.0.read().unwrap_or_else(|e| e.into_inner());
        let mut loads = Vec::new();
        for h in rows.values() {
            if let Some(node) = h.node {
                for mut req in h.furnace.requests(now) {
                    req.port.node = node;
                    loads.push(req);
                }
            }
        }
        loads
    }

    fn next_event_ms(&self, now: u64) -> Option<u64> {
        self.0
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .values()
            .filter(|h| h.node.is_some())
            .filter_map(|h| h.furnace.next_event_ms(now))
            .min()
    }

    fn deliver(&mut self, now: u64) {
        for h in self
            .0
            .write()
            .unwrap_or_else(|e| e.into_inner())
            .values_mut()
        {
            if h.node.is_some() {
                h.io.deliver(now, &mut h.furnace, h.spec.stations);
            }
        }
    }

    fn step(&mut self, now: u64, granted: &[Power]) {
        let mut start = 0;
        for h in self
            .0
            .write()
            .unwrap_or_else(|e| e.into_inner())
            .values_mut()
        {
            let n = if h.node.is_some() {
                h.furnace.requests(now).len()
            } else {
                0
            };
            h.furnace.step(now, &granted[start..start + n]);
            start += n;
        }
    }

    fn supports_parallel_window(&self) -> bool {
        true
    }
}
