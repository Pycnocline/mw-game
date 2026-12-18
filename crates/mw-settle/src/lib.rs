//! Budgeted integer-time catch-up. The caller owns the simulated state,
//! drains its notifications between calls and stores the exact reached clock.
#![forbid(unsafe_code)]

mod codec;
mod notes;
mod scheduler;

pub use codec::DecodeError;
pub use notes::{MergedNote, Note, NoteKind, NoteLog, Report};
pub use scheduler::{Policy, Scheduler};

use serde::{Deserialize, Serialize};

pub trait Settleable {
    /// First event strictly after now, or None for idle bases.
    fn next_event_ms(&self, now_ms: u64) -> Option<u64>;
    /// Settle all activity including events at the endpoint. Repeating the
    /// same timestamp is a no-op.
    fn advance_to(&mut self, to_ms: u64);
    fn drain_notes(&mut self) -> Vec<Note>;

    /// Only return Some when skip_steady is implemented and the entire base,
    /// including resource claims and notifications, has a proven stable span.
    fn steady_run(&self, _now_ms: u64) -> Option<SteadyRun> {
        None
    }
    /// Apply exactly cycles complete periods, preserving all observable state.
    fn skip_steady(&mut self, _run: SteadyRun, _cycles: u64) {}
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SteadyRun {
    pub period_ms: u64,
    pub max_cycles: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Progress {
    pub reached_ms: u64,
    pub steps: u32,
    pub done: bool,
}

impl Progress {
    pub fn encode(&self) -> Vec<u8> {
        codec::encode(b'P', self)
    }
    pub fn decode(bytes: &[u8]) -> Result<Self, DecodeError> {
        codec::decode(b'P', bytes)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettleError {
    Stuck { at_ms: u64 },
}

/// A zero budget leaves the state untouched. An already reached or earlier
/// target never rewinds the caller's clock. Each ordinary advance, including
/// the final idle tail, and each proven stable jump costs exactly one step.
pub fn fast_forward(
    t: &mut dyn Settleable,
    from_ms: u64,
    to_ms: u64,
    budget: u32,
) -> Result<Progress, SettleError> {
    let mut now = from_ms;
    let mut steps = 0;
    while now < to_ms && steps < budget {
        let event = t.next_event_ms(now);
        if event.is_some_and(|at| at <= now) {
            return Err(SettleError::Stuck { at_ms: now });
        }
        steps += 1;
        if let Some(run) = t.steady_run(now) {
            let periods = (to_ms - now).checked_div(run.period_ms).unwrap_or(0);
            if periods >= 2 && run.max_cycles > 0 {
                let cycles = periods.min(run.max_cycles);
                t.skip_steady(run, cycles);
                // cycles * period_ms <= to_ms - now by construction.
                now += cycles * run.period_ms;
                continue;
            }
        }
        now = event.unwrap_or(to_ms).min(to_ms);
        t.advance_to(now);
    }
    Ok(Progress {
        reached_ms: now,
        steps,
        done: now >= to_ms,
    })
}
