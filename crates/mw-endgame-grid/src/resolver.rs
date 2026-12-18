//! 天体解析炉接电网：开工后每秒要 `Rings::power_per_s` 单位，满额拿到才走进度。

use crate::bytes::{R, W};
use mw_endgame::resolver::{Active, Blocked, Intake, Resolver, Rings, Saved, RETURN_FLUID_ML};
use mw_endgame::Key;
use mw_power::{LoadReq, Port, Power, PowerClient};
use std::collections::BTreeMap;

#[derive(Clone)]
pub struct ResolverUnit {
    port: Port,
    r: Resolver,
    samples: u32,
    working_ml: u64,
    out_ml: u64,
    out_cap_ml: u64,
    products: BTreeMap<Key, u64>,
    now: u64,
    held: bool,
    blocked: Option<Blocked>,
    batches: u64,
    spent_milli: u64,
}

impl ResolverUnit {
    pub fn new(port: Port, resolver: Resolver, out_cap_ml: u64) -> Self {
        let mut u = Self {
            port,
            r: resolver,
            samples: 0,
            working_ml: 0,
            out_ml: 0,
            out_cap_ml,
            products: BTreeMap::new(),
            now: 0,
            held: false,
            blocked: None,
            batches: 0,
            spent_milli: 0,
        };
        u.try_start();
        u
    }

    pub fn add_samples(&mut self, n: u32) {
        self.samples += n;
        self.try_start();
    }

    pub fn add_working_fluid(&mut self, ml: u64) {
        self.working_ml += ml;
        self.try_start();
    }

    /// 从高温工质出口罐取走，返回实际取走的毫升数。
    pub fn take_hot_fluid(&mut self, ml: u64) -> u64 {
        let got = ml.min(self.out_ml);
        self.out_ml -= got;
        self.try_start();
        got
    }

    pub fn take_products(&mut self) -> BTreeMap<Key, u64> {
        std::mem::take(&mut self.products)
    }

    /// 为什么现在没开工，订单直接显示。
    pub fn blocked(&self) -> Option<Blocked> {
        self.blocked
    }

    pub fn rings(&self) -> Rings {
        self.r.rings()
    }

    pub fn set_rings(&mut self, rings: Rings) {
        self.r.set_rings(rings);
    }

    pub fn batches_done(&self) -> u64 {
        self.batches
    }

    /// 已耗电，毫单位。
    pub fn spent_milli(&self) -> u64 {
        self.spent_milli
    }

    pub fn hot_fluid_ml(&self) -> u64 {
        self.out_ml
    }

    fn intake(&self) -> Intake {
        Intake {
            samples: self.samples,
            working_ml: self.working_ml,
            out_space_ml: self.out_cap_ml.saturating_sub(self.out_ml),
        }
    }

    fn try_start(&mut self) {
        if self.r.active().is_some() {
            return;
        }
        match self.r.start(&self.intake()) {
            Ok(d) => {
                self.samples -= d.samples;
                self.working_ml -= d.working_ml;
                self.blocked = None;
                self.held = false;
            }
            Err(b) => self.blocked = Some(b),
        }
    }

    fn advance_to(&mut self, now: u64) {
        let dt = now.saturating_sub(self.now);
        self.now = now.max(self.now);
        let Some(a) = self.r.active() else { return };
        if !self.held || dt == 0 {
            return;
        }
        let power = a.rings.power_per_s();
        self.spent_milli += power * dt.min((a.rings.batch_ms() - a.progress_ms) as u64);
        let (_, done) = self.r.advance(dt.min(u32::MAX as u64) as u32, true);
        if let Some(b) = done {
            for (k, n) in b.products {
                *self.products.entry(k).or_default() += n as u64;
            }
            debug_assert_eq!(b.return_ml, RETURN_FLUID_ML);
            self.out_ml = (self.out_ml + b.return_ml).min(self.out_cap_ml);
            self.batches += 1;
            self.held = false;
            self.try_start();
        }
    }

    fn load(&self) -> Option<LoadReq> {
        self.r.active().map(|a| LoadReq {
            id: 0,
            port: self.port,
            min_tier: 0,
            demand: a.rings.power_per_s(),
        })
    }

    pub fn snapshot(&self) -> Vec<u8> {
        let s = self.r.save();
        let mut w = W::default();
        w.u32(self.samples).u64(self.working_ml).u64(self.out_ml);
        w.u64(self.batches).u64(self.spent_milli);
        match s.active {
            Some(a) => {
                w.u8(1)
                    .u8(a.rings.compress)
                    .u8(a.rings.lag)
                    .u8(a.rings.stable);
                w.u32(a.progress_ms);
            }
            None => {
                w.u8(0);
            }
        }
        w.u32(s.remainders.len() as u32);
        for r in &s.remainders {
            w.u32(*r);
        }
        w.u32(self.products.len() as u32);
        for (k, n) in &self.products {
            w.u32(*k).u64(*n);
        }
        w.0
    }

    pub fn restore(&mut self, bytes: &[u8]) -> Result<(), String> {
        let mut r = R(bytes);
        let (samples, working, out) = (r.u32()?, r.u64()?, r.u64()?);
        let (batches, spent) = (r.u64()?, r.u64()?);
        let active = if r.u8()? == 1 {
            let rings = Rings::new(r.u8()?, r.u8()?, r.u8()?).ok_or("环级别不合法")?;
            Some(Active {
                rings,
                progress_ms: r.u32()?,
            })
        } else {
            None
        };
        let n = r.u32()? as usize;
        let remainders = (0..n).map(|_| r.u32()).collect::<Result<Vec<_>, _>>()?;
        let np = r.u32()? as usize;
        let products = (0..np)
            .map(|_| Ok((r.u32()?, r.u64()?)))
            .collect::<Result<BTreeMap<_, _>, String>>()?;
        r.end()?;
        if !self.r.load(&Saved { active, remainders }) {
            return Err("产出表条数不符".into());
        }
        (self.samples, self.working_ml, self.out_ml) = (samples, working, out);
        (self.batches, self.spent_milli, self.products) = (batches, spent, products);
        self.held = false;
        self.try_start();
        Ok(())
    }
}

impl PowerClient for ResolverUnit {
    fn requests(&self, now_ms: u64) -> Vec<LoadReq> {
        let mut at = self.clone();
        at.advance_to(now_ms);
        at.load().into_iter().collect()
    }

    fn next_event_ms(&self, now_ms: u64) -> Option<u64> {
        let mut at = self.clone();
        at.advance_to(now_ms);
        let a = at.r.active()?;
        Some(now_ms + (a.rings.batch_ms() - a.progress_ms) as u64)
    }

    fn step(&mut self, now_ms: u64, granted: &[Power]) {
        self.advance_to(now_ms);
        self.held = match (self.load(), granted.first()) {
            (Some(r), Some(g)) => *g >= r.demand,
            _ => false,
        };
    }
}
