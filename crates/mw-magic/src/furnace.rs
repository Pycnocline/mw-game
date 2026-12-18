use crate::essence::{Essence, Spectrum};
use mw_power::{LoadReq, Port, Power, PowerClient};

/// Units per second the furnace draws while working.
pub const FURNACE_POWER: u64 = 10;
/// Capacity of each output tank, in essence units.
pub const TANK_CAP: u32 = 64;
const BASE_MS: u64 = 4000;
const FREE_TOTAL: u32 = 8;
const EXTRA_MS: u64 = 500;

/// Time to dissolve one item: 4 s, plus 500 ms for every unit past 8 in total.
pub fn dissolve_ms(s: &Spectrum) -> u64 {
    BASE_MS + EXTRA_MS * u64::from(s.total().saturating_sub(FREE_TOTAL))
}

/// Why the furnace does not start the next item.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Waiting {
    pub essence: Essence,
    /// Units of tank space missing.
    pub short: u32,
}

#[derive(Clone, Debug)]
struct Job {
    spec: Spectrum,
    left_ms: u64,
}

/// The dissolving furnace (first tier). Output protection: an item starts only
/// when every essence of its full spectrum has room, so nothing is taken from the
/// order, nothing is spent, and nothing is dissolved in part. Output is credited
/// when the item finishes. Implements [`PowerClient`]: it asks for 10 units per
/// second while working and advances only on a full grant.
#[derive(Clone, Debug)]
pub struct Furnace {
    port: Port,
    tanks: Spectrum,
    queue: Vec<(Spectrum, u32)>,
    job: Option<Job>,
    now: u64,
    held: bool,
    waiting: Option<Waiting>,
    spent_milli: u64,
    done: u32,
}

impl Furnace {
    pub fn new(port: Port) -> Furnace {
        Furnace {
            port,
            tanks: Spectrum::default(),
            queue: Vec::new(),
            job: None,
            now: 0,
            held: false,
            waiting: None,
            spent_milli: 0,
            done: 0,
        }
    }

    /// Order `count` items of one spectrum.
    pub fn order(&mut self, spec: Spectrum, count: u32) {
        self.queue.push((spec, count));
        self.try_start();
    }

    pub fn tanks(&self) -> &Spectrum {
        &self.tanks
    }

    pub fn waiting(&self) -> Option<Waiting> {
        self.waiting
    }

    /// Items finished so far.
    pub fn finished(&self) -> u32 {
        self.done
    }

    /// Energy spent so far, in milliunits.
    pub fn spent_milli(&self) -> u64 {
        self.spent_milli
    }

    /// Remove up to `n` of an essence at time `now`. Returns what was taken.
    pub fn take(&mut self, now: u64, e: Essence, n: u32) -> u32 {
        self.advance_to(now);
        let got = n.min(self.tanks[e]);
        self.tanks[e] -= got;
        self.try_start();
        got
    }

    fn try_start(&mut self) {
        if self.job.is_some() {
            return;
        }
        let Some(&(spec, _)) = self.queue.first() else {
            self.waiting = None;
            return;
        };
        let lack = spec.iter().find_map(|(e, n)| {
            let free = TANK_CAP.saturating_sub(self.tanks[e]);
            (n > free).then(|| Waiting {
                essence: e,
                short: n - free,
            })
        });
        self.waiting = lack;
        if lack.is_some() {
            return;
        }
        self.job = Some(Job {
            spec,
            left_ms: dissolve_ms(&spec),
        });
        self.held = false;
        if self.queue[0].1 <= 1 {
            self.queue.remove(0);
        } else {
            self.queue[0].1 -= 1;
        }
    }

    fn advance_to(&mut self, now: u64) {
        let dt = now.saturating_sub(self.now);
        self.now = now.max(self.now);
        let Some(job) = self.job.as_mut() else { return };
        if !self.held {
            return;
        }
        let ran = dt.min(job.left_ms);
        job.left_ms -= ran;
        self.spent_milli += FURNACE_POWER * ran;
        if job.left_ms == 0 {
            let spec = job.spec;
            self.job = None;
            self.held = false;
            self.tanks.add(&spec, 1);
            self.done += 1;
            self.try_start();
        }
    }

    fn load(&self) -> Option<LoadReq> {
        self.job.as_ref().map(|_| LoadReq {
            id: 0,
            port: self.port,
            min_tier: 0,
            demand: FURNACE_POWER,
        })
    }
}

impl PowerClient for Furnace {
    fn requests(&self, now_ms: u64) -> Vec<LoadReq> {
        let mut at = self.clone();
        at.advance_to(now_ms);
        at.load().into_iter().collect()
    }

    fn next_event_ms(&self, now_ms: u64) -> Option<u64> {
        let mut at = self.clone();
        at.advance_to(now_ms);
        at.job.as_ref().map(|j| now_ms + j.left_ms)
    }

    fn step(&mut self, now_ms: u64, granted: &[Power]) {
        self.advance_to(now_ms);
        self.held = match (self.load(), granted.first()) {
            (Some(r), Some(g)) => *g >= r.demand,
            _ => false,
        };
    }
}
