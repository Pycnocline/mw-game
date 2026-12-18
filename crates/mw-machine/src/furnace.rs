//! A smelting furnace with a temperature of its own.
//!
//! Heat is a state: it climbs 100 degrees a second while the heating load is
//! served, holds at the target for a quarter of the heating power, and falls 50
//! degrees a second when unpowered. Temperatures are integer millidegrees, so the
//! result does not depend on how the caller slices time. A batch starts once the
//! furnace reaches its target; the time it runs is locked at that moment, 10%
//! shorter for every 500 degrees above the recipe temperature, at most 30%. It only
//! progresses while it is powered and at or above the recipe temperature. Every
//! 20th batch starts with a lining brick taken from the stock.
//!
//! This is the thermal model alone, with no world, items or structure: a caller
//! maps a formed structure to [`FurnaceSpec`] and moves items itself.
use mw_power::{Energy, LoadReq, Port, Power, PowerClient};

const RISE: u64 = 100; // millidegrees per ms
const FALL: u64 = 50;
const MD: u64 = 1000;
const BONUS_STEP_MD: u64 = 500 * MD;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FurnaceSpec {
    pub port: Port,
    /// Power while heating; a quarter of it holds the target.
    pub heat_power: Power,
    /// Batches that can run at once.
    pub stations: usize,
    /// Batches one brick lasts for.
    pub brick_every: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FurnaceRecipe {
    pub temp_deg: u32,
    pub duration_ms: u64,
    pub power: Power,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FurnaceBlock {
    NoOrder,
    MissingBricks,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Run {
    pub(crate) progress_ms: u64,
    pub(crate) locked_ms: u64,
}

/// Which loads were served over the current stretch, in request order.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Held {
    pub(crate) heat: bool,
    pub(crate) hold: bool,
    pub(crate) runs: Vec<bool>,
}

#[derive(Clone, Debug)]
pub struct Furnace {
    pub(crate) spec: FurnaceSpec,
    pub(crate) recipe: FurnaceRecipe,
    pub(crate) target_md: u64,
    pub(crate) temp_md: u64,
    pub(crate) left: u64,
    pub(crate) bricks: u32,
    pub(crate) started: u64,
    pub(crate) delivered: u64,
    pub(crate) runs: Vec<Run>,
    pub(crate) anchor: u64,
    pub(crate) held: Held,
    pub(crate) energy: Energy,
}

impl Furnace {
    pub fn new(spec: FurnaceSpec, recipe: FurnaceRecipe) -> Self {
        Self {
            spec,
            recipe,
            target_md: 0,
            temp_md: 0,
            left: 0,
            bricks: 0,
            started: 0,
            delivered: 0,
            runs: Vec::new(),
            anchor: 0,
            held: Held::default(),
            energy: 0,
        }
    }

    /// Order `batches` more batches at `target_deg`, never below the recipe.
    pub fn order(&mut self, batches: u64, target_deg: u32) -> Result<(), &'static str> {
        if target_deg < self.recipe.temp_deg {
            return Err("target below the recipe temperature");
        }
        self.left = batches;
        self.target_md = u64::from(target_deg) * MD;
        Ok(())
    }

    pub fn add_bricks(&mut self, n: u32) {
        self.bricks += n;
    }

    pub fn temp_deg(&self) -> u32 {
        (self.temp_md / MD) as u32
    }
    pub fn delivered(&self) -> u64 {
        self.delivered
    }
    pub fn energy_used(&self) -> Energy {
        self.energy
    }
    pub fn running(&self) -> usize {
        self.runs.len()
    }
    pub fn progress_ms(&self) -> Vec<u64> {
        self.runs.iter().map(|r| r.progress_ms).collect()
    }
    pub fn bricks(&self) -> u32 {
        self.bricks
    }

    /// Why no new batch starts, once the furnace is at its target.
    pub fn blocked(&self) -> Option<FurnaceBlock> {
        if self.left == 0 {
            return Some(FurnaceBlock::NoOrder);
        }
        (self.needs_brick() && self.bricks == 0).then_some(FurnaceBlock::MissingBricks)
    }

    fn needs_brick(&self) -> bool {
        self.started % self.spec.brick_every.max(1) == 0
    }
    fn active(&self) -> bool {
        self.left > 0 || !self.runs.is_empty()
    }
    fn rec_md(&self) -> u64 {
        u64::from(self.recipe.temp_deg) * MD
    }

    /// Finish what is done and start what can start. Idempotent at one instant.
    fn settle(&mut self) {
        let before = self.runs.len();
        let mut done = 0;
        let held = &mut self.held.runs;
        let mut i = 0;
        self.runs.retain(|r| {
            let keep = r.progress_ms < r.locked_ms;
            if !keep {
                done += 1;
                if i < held.len() {
                    held.remove(i);
                }
            } else {
                i += 1;
            }
            keep
        });
        self.delivered += done;
        debug_assert!(self.runs.len() + done as usize == before);
        while self.runs.len() < self.spec.stations
            && self.left > 0
            && self.target_md > 0
            && self.temp_md >= self.target_md
            && (!self.needs_brick() || self.bricks > 0)
        {
            if self.needs_brick() {
                self.bricks -= 1;
            }
            let steps = ((self.temp_md - self.rec_md()) / BONUS_STEP_MD).min(3);
            let locked = self.recipe.duration_ms * (10 - steps) / 10;
            self.runs.push(Run {
                progress_ms: 0,
                locked_ms: locked.max(1),
            });
            self.held.runs.push(false);
            self.started += 1;
            self.left -= 1;
        }
        self.held.runs.resize(self.runs.len(), false);
    }

    /// Milliseconds to the next change of behaviour under the held grants.
    fn event_dt(&self) -> Option<u64> {
        let hot = self.temp_md >= self.rec_md();
        let mut dt: Option<u64> = None;
        let mut min = |v: u64| dt = Some(dt.map_or(v, |d| d.min(v)).max(1));
        if self.held.heat && self.temp_md < self.target_md {
            min((self.target_md - self.temp_md).div_ceil(RISE));
            if !hot && !self.runs.is_empty() {
                min((self.rec_md() - self.temp_md).div_ceil(RISE));
            }
        } else if !self.held.hold && self.temp_md > 0 && hot && !self.runs.is_empty() {
            min((self.temp_md - self.rec_md()) / FALL + 1);
        }
        if hot {
            for (r, &on) in self.runs.iter().zip(&self.held.runs) {
                if on {
                    min(r.locked_ms - r.progress_ms);
                }
            }
        }
        dt
    }

    fn advance_to(&mut self, now: u64) {
        while self.anchor < now {
            let dt = self
                .event_dt()
                .map_or(now - self.anchor, |e| e.min(now - self.anchor));
            let hot = self.temp_md >= self.rec_md();
            if self.held.heat {
                self.temp_md = (self.temp_md + RISE * dt).min(self.target_md);
                self.energy += self.spec.heat_power * dt;
            } else if self.held.hold {
                self.energy += self.spec.heat_power / 4 * dt;
            } else {
                self.temp_md -= (FALL * dt).min(self.temp_md);
            }
            if hot {
                for (r, &on) in self.runs.iter_mut().zip(&self.held.runs) {
                    if on {
                        r.progress_ms += dt;
                        self.energy += self.recipe.power * dt;
                    }
                }
            }
            self.anchor += dt;
            self.settle();
        }
        self.settle();
    }

    fn loads(&self) -> Vec<LoadReq> {
        let mut out = Vec::new();
        let mut push = |demand: Power| {
            out.push(LoadReq {
                id: 0,
                port: self.spec.port,
                min_tier: 0,
                demand,
            })
        };
        if self.active() {
            if self.temp_md < self.target_md {
                push(self.spec.heat_power);
            } else {
                push(self.spec.heat_power / 4);
            }
        }
        if self.temp_md >= self.rec_md() {
            for _ in &self.runs {
                push(self.recipe.power);
            }
        }
        out
    }
}

impl PowerClient for Furnace {
    fn requests(&self, now: u64) -> Vec<LoadReq> {
        let mut at = self.clone();
        at.advance_to(now);
        at.loads()
    }

    fn next_event_ms(&self, now: u64) -> Option<u64> {
        let mut at = self.clone();
        at.advance_to(now);
        at.event_dt().map(|d| now + d)
    }

    fn step(&mut self, now: u64, granted: &[Power]) {
        self.advance_to(now);
        let loads = self.loads();
        let mut it = loads.iter().zip(granted);
        let ok = |l: Option<(&LoadReq, &Power)>| l.is_some_and(|(r, g)| *g >= r.demand);
        let mut held = Held::default();
        if self.active() {
            let on = ok(it.next());
            if self.temp_md < self.target_md {
                held.heat = on;
            } else {
                held.hold = on;
            }
        }
        held.runs = it.map(|(r, g)| *g >= r.demand).collect();
        held.runs.resize(self.runs.len(), false);
        self.held = held;
    }
}
