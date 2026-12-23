//! Lines as grid clients, so the world driver advances them with everything
//! else. Ends are shared handles: the owner of a chest, tank or machine face
//! keeps its own handle and sees every change at once.
//!
//! A motor pump asks the grid for its energy at each pulse time. If the entry
//! is still occupied at that moment the pulse does not happen, and the energy
//! granted for it is not used.

use crate::belt::Line;
use crate::fluid::FluidLine;
use crate::grid::{Granted, MotorPort};
use crate::pump::{Drive, Pump};
use crate::store::{ItemStore, Nothing, Tank};
use mw_power::{LoadReq, Power as Watts, PowerClient};
use std::sync::{Arc, RwLock, RwLockWriteGuard};

pub type Shared<T> = Arc<RwLock<T>>;

fn write_lock<T: ?Sized>(lock: &RwLock<T>) -> RwLockWriteGuard<'_, T> {
    lock.write().unwrap_or_else(|e| e.into_inner())
}

/// Item line with an optional pump at its entry.
pub struct ItemLink {
    pub line: Line,
    pub pump: Option<Pump>,
    /// Grid port of a motor pump. Not needed for other drives.
    pub motor: Option<MotorPort>,
    /// Pulled from by the line itself when there is no pump.
    pub src: Shared<dyn ItemStore>,
    pub dst: Shared<dyn ItemStore>,
}

impl ItemLink {
    fn advance(&mut self, now_ms: u64) {
        // 与 FluidLine（按 50ms 分 tick、需用 elapsed_ms 含 pending_ms）不同，
        // belt::Line::now_ms 已逐毫秒计入全部经过时间，两者语义等价。
        let dt = now_ms.saturating_sub(self.line.now_ms());
        let pumped = self.pump.is_some();
        assert!(
            pumped || !Arc::ptr_eq(&self.src, &self.dst),
            "ItemLink src and dst cannot alias"
        );
        if self.line.advance_in_flight(dt, pumped) {
            return;
        }
        if pumped {
            let mut dst = write_lock(&self.dst);
            self.line.advance(dt, &mut Nothing, &mut *dst);
        } else if self.line.limit.is_none() && !self.line.can_reach_exit(dt) {
            // 限量线取货要看出口一端已有多少，所以不能只锁来源。
            let mut src = write_lock(&self.src);
            self.line.advance(dt, &mut *src, &mut Nothing);
        } else {
            // 保持先目标后来源的锁序。出口堵塞时，只有入口腾空才需要锁来源。
            let mut dst = write_lock(&self.dst);
            let mut src = None;
            self.line.advance_with(
                dt,
                |line, dst| line.pull(&mut **src.get_or_insert_with(|| write_lock(&self.src)), dst),
                &mut *dst,
            );
        }
    }

    fn pulse_due(&self, now_ms: u64) -> bool {
        self.pump.as_ref().and_then(Pump::due_ms) == Some(now_ms)
    }
}

impl PowerClient for ItemLink {
    fn requests(&self, now_ms: u64) -> Vec<LoadReq> {
        let motor = self.pump.as_ref().is_some_and(|p| p.drive == Drive::Motor);
        match (&self.motor, motor && self.pulse_due(now_ms)) {
            (Some(port), true) => vec![port.load(0)],
            _ => Vec::new(),
        }
    }

    fn next_event_ms(&self, now_ms: u64) -> Option<u64> {
        let line = self.line.next_event_ms();
        let pump = self.pump.as_ref().and_then(Pump::due_ms);
        [line, pump]
            .into_iter()
            .flatten()
            .filter(|&t| t > now_ms)
            .min()
    }

    fn deliver(&mut self, now_ms: u64) {
        self.advance(now_ms);
    }

    fn step(&mut self, now_ms: u64, granted: &[Watts]) {
        self.advance(now_ms);
        if !self.pulse_due(now_ms) {
            return;
        }
        let alloc_units = granted.first().copied().unwrap_or(0);
        let mut power = Granted::from_units(alloc_units);
        let mut pump = self.pump.take().expect("pulse_due implies a pump");
        let mut src = write_lock(&self.src);
        let _ = pump.pulse(&mut self.line, &mut *src, &mut power);
        pump.consume_due();
        self.pump = Some(pump);
    }
}

/// Fluid line between two tanks. Needs no power.
pub struct FluidLink {
    pub line: FluidLine,
    pub src: Shared<Tank>,
    pub dst: Shared<Tank>,
}

impl AsRef<FluidLink> for FluidLink {
    fn as_ref(&self) -> &FluidLink {
        self
    }
}

impl AsMut<FluidLink> for FluidLink {
    fn as_mut(&mut self) -> &mut FluidLink {
        self
    }
}

impl PowerClient for FluidLink {
    fn requests(&self, _: u64) -> Vec<LoadReq> {
        Vec::new()
    }

    fn next_event_ms(&self, now_ms: u64) -> Option<u64> {
        // 空管的首个进液 tick 同样影响下游的开工时刻。
        let next = self.line.next_event_ms().or_else(|| {
            if !self.line.source_open() {
                return None;
            }
            self.src
                .read()
                .unwrap_or_else(|e| e.into_inner())
                .contents()?;
            self.line.now_ms().checked_add(crate::fluid::TICK_MS)
        });
        next.filter(|&t| t > now_ms)
    }

    fn step(&mut self, now_ms: u64, _: &[Watts]) {
        self.deliver(now_ms);
    }

    fn deliver(&mut self, now_ms: u64) {
        self.advance(now_ms.saturating_sub(self.line.elapsed_ms()));
    }
}

impl FluidLink {
    /// Runs the line for `dt` ms. True when it reached a state that stays the
    /// same until one of the tanks or a port lock changes.
    pub(crate) fn advance(&mut self, dt: u64) -> bool {
        assert!(
            !Arc::ptr_eq(&self.src, &self.dst),
            "FluidLink src and dst cannot alias"
        );
        if dt == 0 || self.line.defer_partial(dt) {
            return false;
        }
        let mut src = write_lock(&self.src);
        let mut dst = write_lock(&self.dst);
        self.line.advance(dt, &mut src, &mut dst)
    }
}
