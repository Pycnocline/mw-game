//! Fluid line: segments with a volume cap and a throughput in ml per second.
//!
//! Time is cut into fixed 50 ms ticks so results do not depend on how the
//! caller slices its updates. Rates keep a fractional budget between ticks.

use crate::logistics_x_later::Epoch;
use crate::store::Tank;
use crate::tier::Heat;
use crate::{Blocked, FluidId};

pub const TICK_MS: u64 = 50;
/// Budget units per millilitre: rate (ml/s) * 50 ms = rate / 20 ml.
const UNIT: u32 = (1_000 / TICK_MS) as u32;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FluidSegment {
    pub capacity_ml: u32,
    pub rate_ml_per_s: u32,
}

impl FluidSegment {
    /// Material tier `t` pipe: `1000 * (t + 1)` ml, same cap per second.
    pub fn tier(t: u32) -> Self {
        let v = 1_000 * (t + 1);
        Self {
            capacity_ml: v,
            rate_ml_per_s: v,
        }
    }
}

#[derive(Clone, Debug)]
pub struct FluidLine {
    permits: [Option<crate::logistics_x_later::Permit>; 2],
    segs: Vec<FluidSegment>,
    volume: Vec<u32>,
    budget: Vec<u32>,
    entry_budget: u32,
    fluid: Option<FluidId>,
    pending_ms: u64,
    now_ms: u64,
    /// Hottest fluid this line accepts.
    pub rating: Heat,
    /// Heat of what the source offers. Set by the caller from the fluid.
    pub source_heat: Heat,
    /// Why the last tick could not move more, if it could not.
    pub blocked: Option<Blocked>,
}

impl FluidLine {
    pub fn new(segs: Vec<FluidSegment>) -> Self {
        let n = segs.len();
        Self {
            permits: [None, None],
            segs,
            volume: vec![0; n],
            budget: vec![0; n],
            entry_budget: 0,
            fluid: None,
            pending_ms: 0,
            now_ms: 0,
            rating: Heat::Extreme,
            source_heat: Heat::Ambient,
            blocked: None,
        }
    }

    pub fn in_transit(&self) -> u32 {
        self.volume.iter().sum()
    }

    pub fn fluid(&self) -> Option<FluidId> {
        self.fluid
    }

    /// Absolute next tick boundary. The clock counts complete ticks only.
    pub fn next_event_ms(&self) -> Option<u64> {
        (self.in_transit() > 0).then(|| self.now_ms.saturating_add(TICK_MS))
    }

    /// How full each segment is, in thousandths of its capacity.
    pub fn fill_permille(&self) -> Vec<u32> {
        self.volume
            .iter()
            .zip(&self.segs)
            .map(|(&v, g)| (u64::from(v) * 1_000 / u64::from(g.capacity_ml.max(1))) as u32)
            .collect()
    }

    pub fn volumes(&self) -> &[u32] {
        &self.volume
    }

    pub fn now_ms(&self) -> u64 {
        self.now_ms
    }

    /// The host has already paid this much time, including the partial tick.
    pub(crate) fn elapsed_ms(&self) -> u64 {
        self.now_ms.saturating_add(self.pending_ms)
    }

    // The host need not lock either tank until the next tick boundary.
    pub(crate) fn defer_partial(&mut self, dt: u64) -> bool {
        if dt >= TICK_MS.saturating_sub(self.pending_ms) {
            return false;
        }
        self.pending_ms += dt;
        true
    }

    /// Rebind runtime permissions without changing transit or its saved state.
    pub fn bind_ports(
        &mut self,
        source: Option<crate::logistics_x_later::Permit>,
        target: Option<crate::logistics_x_later::Permit>,
    ) {
        self.permits = [source, target];
    }

    /// Counters that move when a lock on either port changes.
    pub(crate) fn permit_epochs(&self) -> impl Iterator<Item = &Epoch> {
        self.permits.iter().flatten().map(|p| p.epoch())
    }

    /// The source may supply fluid or receive a return during dismantling.
    pub fn source_open(&self) -> bool {
        self.permits[0].as_ref().is_none_or(|p| p.allows())
    }

    /// Moves fluid for `dt` ms. True when the last tick changed nothing, not even
    /// a rate budget: every further tick is the same until one of the ends changes.
    pub fn advance(&mut self, dt: u64, src: &mut Tank, dst: &mut Tank) -> bool {
        // Denied ports act as an empty source or a full receiver. Already
        // transported liquid stays metered by the original line clock.
        let mut empty = Tank::new(0);
        let mut full = Tank::new(0);
        let src = if self.source_open() { src } else { &mut empty };
        let dst = if self.permits[1].as_ref().is_none_or(|p| p.allows()) {
            dst
        } else {
            &mut full
        };
        if self.pending_ms + dt >= 2 * TICK_MS && self.is_empty() && src.contents().is_none() {
            self.rest(dt);
            self.blocked = None;
            return true;
        }
        self.pending_ms += dt;
        let mut settled = false;
        while self.pending_ms >= TICK_MS {
            self.pending_ms -= TICK_MS;
            self.now_ms += TICK_MS;
            settled = self.tick(src, dst);
        }
        settled
    }

    /// Time paid towards the next tick.
    pub(crate) fn pending_ms(&self) -> u64 {
        self.pending_ms
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.fluid.is_none() && self.volume.iter().all(|&v| v == 0)
    }

    /// True when nothing can happen before the source changes: the line is empty
    /// and `src` has nothing to offer it.
    pub(crate) fn is_idle(&self, src: &Tank) -> bool {
        self.is_empty() && (src.contents().is_none() || !self.source_open())
    }

    /// Passes `ms` in which no fluid can move. Only the clock and the budgets
    /// change: each tick adds the rate and clamps to `UNIT - 1`.
    pub(crate) fn rest(&mut self, ms: u64) {
        self.pending_ms += ms;
        let ticks = self.pending_ms / TICK_MS;
        if ticks == 0 {
            return;
        }
        self.now_ms += ticks * TICK_MS;
        self.pending_ms %= TICK_MS;
        let rest = |budget: &mut u32, rate: u32| {
            let added = ticks.saturating_mul(u64::from(rate));
            *budget = added
                .saturating_add(u64::from(*budget))
                .min(u64::from(UNIT - 1)) as u32;
        };
        for (budget, seg) in self.budget.iter_mut().zip(&self.segs) {
            rest(budget, seg.rate_ml_per_s);
        }
        rest(&mut self.entry_budget, self.segs[0].rate_ml_per_s);
    }

    /// Takes everything out of the line, for a rebuild that must not lose any.
    pub fn drain(&mut self) -> Option<(FluidId, u32)> {
        let total = self.in_transit();
        let fluid = self.fluid.take()?;
        self.volume.iter_mut().for_each(|v| *v = 0);
        (total > 0).then_some((fluid, total))
    }

    fn allowance(budget: &mut u32, rate: u32) -> u32 {
        *budget += rate;
        *budget / UNIT
    }

    // Returns true when the tick left volumes and budgets exactly as they were.
    fn tick(&mut self, src: &mut Tank, dst: &mut Tank) -> bool {
        let n = self.segs.len();
        let mut settled = true;
        self.blocked = None;
        // Downstream first. Each segment spends only its own allowance,
        // so we can settle its budget immediately without two scratch arrays.
        let last = n - 1;
        let before = self.budget[last];
        let allowance = Self::allowance(&mut self.budget[last], self.segs[last].rate_ml_per_s);
        let mut moved = 0;
        if let Some(f) = self.fluid {
            let want = self.volume[last].min(allowance);
            match dst.fill(f, want) {
                Ok(k) => {
                    self.volume[last] -= k;
                    moved = k;
                    if k < want {
                        self.blocked = Some(Blocked::ReceiverFull);
                    }
                }
                Err(e) => self.blocked = Some(e),
            }
        }
        self.budget[last] = (self.budget[last] - moved * UNIT).min(UNIT - 1);
        settled &= moved == 0 && self.budget[last] == before;
        for i in (0..last).rev() {
            let before = self.budget[i];
            let allowance = Self::allowance(&mut self.budget[i], self.segs[i].rate_ml_per_s);
            let k = self.volume[i]
                .min(allowance)
                .min(self.segs[i + 1].capacity_ml - self.volume[i + 1]);
            self.volume[i] -= k;
            self.volume[i + 1] += k;
            self.budget[i] = (self.budget[i] - k * UNIT).min(UNIT - 1);
            settled &= k == 0 && self.budget[i] == before;
        }
        // Entry takes from the source into segment 0.
        let before = self.entry_budget;
        let room = self.segs[0].capacity_ml - self.volume[0];
        let want = room.min(Self::allowance(
            &mut self.entry_budget,
            self.segs[0].rate_ml_per_s,
        ));
        let mut pulled = 0;
        if let Some((f, avail)) = src.contents() {
            if self.source_heat > self.rating {
                self.blocked = Some(Blocked::TooHot);
            } else if self.fluid.is_some_and(|c| c != f) && self.in_transit() > 0 {
                self.blocked = Some(Blocked::FluidMismatch);
            } else if let Some((_, k)) = src.drain(want.min(avail)) {
                self.fluid = Some(f);
                self.volume[0] += k;
                pulled = k;
            }
        }
        if self.in_transit() == 0 {
            self.fluid = None;
        }
        self.entry_budget =
            (self.entry_budget - pulled.min(self.entry_budget / UNIT) * UNIT).min(UNIT - 1);
        settled && pulled == 0 && self.entry_budget == before
    }
}

mod state;
pub use state::FluidLineState;
