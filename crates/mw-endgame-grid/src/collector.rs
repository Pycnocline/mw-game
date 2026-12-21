//! 微粒收集器接电网：每个收集单元每秒要 [`POWER_PER_UNIT`] 单位（占位值），满额拿到才走进度。

use crate::bytes::{R, W};
use mw_endgame::archive::{Collector, PARTICLE_MS};
use mw_power::{LoadReq, Port, Power, PowerClient};

/// 每个收集单元的功率，单位每秒。
pub const POWER_PER_UNIT: Power = 20;

#[derive(Clone)]
pub struct CollectorUnit {
    port: Port,
    c: Collector,
    now: u64,
    held: bool,
    made: u64,
}

impl CollectorUnit {
    pub fn new(port: Port, units: u32) -> Self {
        Self {
            port,
            c: Collector::new(units),
            now: 0,
            held: false,
            made: 0,
        }
    }

    /// 产出的星际微粒，取走后清零。
    pub fn take(&mut self) -> u64 {
        std::mem::take(&mut self.made)
    }

    pub fn progress_ms(&self) -> u64 {
        self.c.progress_ms()
    }

    /// 已产出、还没取走的份数。
    pub fn made(&self) -> u64 {
        self.made
    }

    /// 取走 `n` 份（不超过已产出的），返回实际取走的份数。容器装不下时只取装得下的，余下留着。
    pub fn take_up_to(&mut self, n: u64) -> u64 {
        let n = n.min(self.made);
        self.made -= n;
        n
    }

    /// 方块在电网里的端口随电缆改动变，宿主每次求解前换成最新的。
    pub fn set_port(&mut self, port: Port) {
        self.port = port;
    }

    pub fn units(&self) -> u32 {
        self.c.units
    }

    fn advance_to(&mut self, now: u64) {
        let dt = now.saturating_sub(self.now);
        self.now = now.max(self.now);
        self.made += self.c.advance(dt, self.held);
    }

    pub fn snapshot(&self) -> Vec<u8> {
        let mut w = W::default();
        w.u32(self.c.units).u64(self.c.save()).u64(self.made);
        w.0
    }

    /// 按已知的供电状态推进到 `now_ms` 再取字节快照：事件之间存档不丢这段进度。
    pub fn snapshot_at(&self, now_ms: u64) -> Vec<u8> {
        let mut at = self.clone();
        at.advance_to(now_ms);
        at.snapshot()
    }

    pub fn restore(&mut self, bytes: &[u8]) -> Result<(), String> {
        let mut r = R(bytes);
        let (units, progress, made) = (r.u32()?, r.u64()?, r.u64()?);
        r.end()?;
        self.c.units = units;
        self.c.load(progress);
        self.made = made;
        self.held = false;
        Ok(())
    }
}

impl PowerClient for CollectorUnit {
    fn requests(&self, _now_ms: u64) -> Vec<LoadReq> {
        let demand = POWER_PER_UNIT * self.c.units as u64;
        vec![LoadReq {
            id: 0,
            port: self.port,
            min_tier: 0,
            demand,
        }]
    }

    fn next_event_ms(&self, now_ms: u64) -> Option<u64> {
        let units = self.c.units as u64;
        if units == 0 || !self.held {
            return None;
        }
        // 已走到 now 才看剩余。
        let mut at = self.clone();
        at.advance_to(now_ms);
        let left = PARTICLE_MS - at.c.progress_ms();
        Some(now_ms + left.div_ceil(units))
    }

    fn step(&mut self, now_ms: u64, granted: &[Power]) {
        self.advance_to(now_ms);
        let demand = POWER_PER_UNIT * self.c.units as u64;
        self.held = granted.first().is_some_and(|g| *g >= demand);
    }
}
