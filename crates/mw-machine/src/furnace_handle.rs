use crate::furnace::Furnace;
use mw_power::{LoadReq, Power, PowerClient};

/// A shared furnace, so the caller can read it while the plant drives it.
#[derive(Clone)]
pub struct FurnaceHandle(pub std::sync::Arc<std::sync::RwLock<Furnace>>);

impl PowerClient for FurnaceHandle {
    fn requests(&self, now: u64) -> Vec<LoadReq> {
        self.0
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .requests(now)
    }
    fn next_event_ms(&self, now: u64) -> Option<u64> {
        self.0
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .next_event_ms(now)
    }
    fn step(&mut self, now: u64, granted: &[Power]) {
        self.0
            .write()
            .unwrap_or_else(|e| e.into_inner())
            .step(now, granted)
    }
}
