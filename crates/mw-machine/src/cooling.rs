//! Cooling for hot ingots: a rack that needs no power and a powered cooler.
//!
//! Both are deterministic on the game clock. The rack cools each piece for a fixed
//! time. The cooler takes coolant from a tank when a piece starts and puts the same
//! amount of warm fluid in its output tank when the piece is done, so no fluid is
//! lost; a piece without power keeps its progress.
use crate::recipe::FluidId;
use mw_logistics::client::Shared;
use mw_logistics::store::Tank;
use mw_power::{LoadReq, Port, Power, PowerClient};

/// Pieces cool side by side, each on its own timer.
#[derive(Clone, Debug)]
pub struct CoolingRack {
    slots: usize,
    cool_ms: u64,
    left: Vec<u64>,
    cooled: u32,
    now: u64,
}

impl CoolingRack {
    pub fn new(slots: usize, cool_ms: u64) -> Self {
        Self {
            slots,
            cool_ms,
            left: Vec::new(),
            cooled: 0,
            now: 0,
        }
    }

    /// Put hot pieces in at `now`; returns how many fit.
    pub fn put(&mut self, now: u64, n: u32) -> u32 {
        self.step(now);
        let fit = (self.slots - self.left.len()).min(n as usize);
        self.left.extend(std::iter::repeat_n(self.cool_ms, fit));
        fit as u32
    }

    pub fn step(&mut self, now: u64) {
        let dt = now.saturating_sub(self.now);
        self.now = self.now.max(now);
        let before = self.left.len();
        self.left.retain_mut(|l| {
            *l = l.saturating_sub(dt);
            *l > 0
        });
        self.cooled += (before - self.left.len()) as u32;
    }

    /// Take the pieces that finished.
    pub fn take(&mut self, now: u64) -> u32 {
        self.step(now);
        std::mem::take(&mut self.cooled)
    }

    pub fn cooling(&self) -> usize {
        self.left.len()
    }

    /// Pieces already finished and waiting to be taken.
    pub fn cooled(&self) -> u32 {
        self.cooled
    }

    /// Capture mutable cooling timers without cloning fixed slot limits.
    pub fn capture(&self) -> CoolingRackState {
        CoolingRackState {
            left: self.left.clone(),
            cooled: self.cooled,
            now: self.now,
        }
    }

    /// Restore previously captured cooling timers.
    pub fn restore(&mut self, s: CoolingRackState) {
        self.left = s.left;
        self.left.truncate(self.slots);
        self.cooled = s.cooled;
        self.now = s.now;
    }
}

/// Plain-data state of a [`CoolingRack`] excluding fixed slots and cool time.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CoolingRackState {
    pub left: Vec<u64>,
    pub cooled: u32,
    pub now: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CoolerSpec {
    pub port: Port,
    pub slots: usize,
    pub cool_ms: u64,
    /// Power for each piece while it cools.
    pub power: Power,
    pub coolant: FluidId,
    pub warm: FluidId,
    pub ml_per_piece: u32,
}

#[derive(Clone)]
pub struct Cooler {
    spec: CoolerSpec,
    coolant_in: Shared<Tank>,
    warm_out: Shared<Tank>,
    waiting: u32,
    runs: Vec<u64>,
    on: Vec<bool>,
    done: u32,
    anchor: u64,
}

impl Cooler {
    pub fn new(spec: CoolerSpec, coolant_in: Shared<Tank>, warm_out: Shared<Tank>) -> Self {
        Self {
            spec,
            coolant_in,
            warm_out,
            waiting: 0,
            runs: Vec::new(),
            on: Vec::new(),
            done: 0,
            anchor: 0,
        }
    }

    pub fn put(&mut self, n: u32) {
        self.waiting += n;
    }
    pub fn take(&mut self) -> u32 {
        std::mem::take(&mut self.done)
    }
    pub fn waiting(&self) -> u32 {
        self.waiting
    }
    pub fn cooling(&self) -> usize {
        self.runs.len()
    }

    /// A copy on private tank copies, so looking ahead never moves real fluid.
    fn projected(&self, now: u64) -> Self {
        let mut at = self.clone();
        at.coolant_in = std::sync::Arc::new(std::sync::RwLock::new(
            self.coolant_in
                .read()
                .unwrap_or_else(|e| e.into_inner())
                .clone(),
        ));
        at.warm_out = std::sync::Arc::new(std::sync::RwLock::new(
            self.warm_out
                .read()
                .unwrap_or_else(|e| e.into_inner())
                .clone(),
        ));
        at.advance_to(now);
        at
    }

    /// Start pieces while there is a slot, coolant, and room for the warm fluid.
    fn settle(&mut self) {
        let s = self.spec;
        while self.waiting > 0 && self.runs.len() < s.slots {
            let held: u32 = self.runs.len() as u32 * s.ml_per_piece;
            let ok_out = {
                let out = self.warm_out.read().unwrap_or_else(|e| e.into_inner());
                out.space() >= held + s.ml_per_piece
                    && out.contents().is_none_or(|(f, _)| f == s.warm)
            };
            if !ok_out {
                break;
            }
            let mut inn = self.coolant_in.write().unwrap_or_else(|e| e.into_inner());
            let ok_in = inn
                .contents()
                .is_some_and(|(f, n)| f == s.coolant && n >= s.ml_per_piece);
            if !ok_in {
                break;
            }
            inn.drain(s.ml_per_piece);
            self.waiting -= 1;
            self.runs.push(s.cool_ms);
            self.on.push(false);
        }
    }

    fn event_dt(&self) -> Option<u64> {
        let left = self.runs.iter().zip(&self.on);
        left.filter(|(_, &on)| on).map(|(&l, _)| l).min()
    }

    fn advance_to(&mut self, now: u64) {
        while self.anchor < now {
            let dt = self
                .event_dt()
                .map_or(now - self.anchor, |e| e.min(now - self.anchor));
            for (l, &on) in self.runs.iter_mut().zip(&self.on) {
                if on {
                    *l -= dt;
                }
            }
            self.anchor += dt;
            self.finish();
        }
        self.finish();
        self.settle();
    }

    fn finish(&mut self) {
        let mut i = 0;
        while i < self.runs.len() {
            if self.runs[i] == 0 {
                self.runs.remove(i);
                self.on.remove(i);
                self.done += 1;
                let _ = self
                    .warm_out
                    .write()
                    .unwrap_or_else(|e| e.into_inner())
                    .fill(self.spec.warm, self.spec.ml_per_piece);
            } else {
                i += 1;
            }
        }
        self.on.resize(self.runs.len(), false);
    }
}

impl PowerClient for Cooler {
    fn requests(&self, now: u64) -> Vec<LoadReq> {
        let at = self.projected(now);
        let load = LoadReq {
            id: 0,
            port: self.spec.port,
            min_tier: 0,
            demand: self.spec.power,
        };
        vec![load; at.runs.len()]
    }

    fn next_event_ms(&self, now: u64) -> Option<u64> {
        let at = self.projected(now);
        at.event_dt().map(|d| now + d)
    }

    fn step(&mut self, now: u64, granted: &[Power]) {
        self.advance_to(now);
        self.on = granted.iter().map(|&g| g >= self.spec.power).collect();
        self.on.resize(self.runs.len(), false);
    }
}
