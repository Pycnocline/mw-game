//! Deterministic, single-press / single-assembler reference model for M0.
#![forbid(unsafe_code)]

use mw_core::{Delivery, Order, Recipe, Snapshot};
use std::collections::VecDeque;

/// All mutable state is local to the line. Counts inside the line are whole batches.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
    order: Order,
    recipe: Recipe,
    command_time_limit_ms: u64,
    now: u64,
    powered: bool,
    // Some(0) is a held batch that has just started. None means an empty press.
    press_progress: Option<u64>,
    pressed: u64,
    arrivals: VecDeque<u64>,
    waiting: u64,
    assembly_end: Option<u64>,
    delivered: u64,
    completed_at: Option<u64>,
    // Fixed arrival delay, unlimited FIFO queue, continuously powered assembler.
    // A change to any assumption requires recomputing this dispatched-batch ETA.
    committed_end: u64,
}

impl Line {
    /// Supply the final power setting at time zero, before the first batch starts.
    pub fn new(order: Order, recipe: Recipe, powered: bool) -> Result<Self, &'static str> {
        if order.batch_units == 0 || order.units == 0 || order.units % order.batch_units != 0 {
            return Err("units must be a positive multiple of positive batch_units");
        }
        if recipe.press_batch_ms == 0 {
            return Err("press_batch_ms must be positive");
        }
        if recipe.transport_ms == 0 {
            return Err("transport_ms must be positive");
        }
        if recipe.assembly_batch_ms == 0 {
            return Err("assembly_batch_ms must be positive");
        }
        // Even fully serial production after a power change must fit in the clock.
        // This bound depends only on the recipe and order, never on a future command.
        let serial_duration = recipe
            .press_batch_ms
            .checked_add(recipe.transport_ms)
            .and_then(|v| v.checked_add(recipe.assembly_batch_ms))
            .and_then(|v| v.checked_mul(order.units / order.batch_units))
            .ok_or("simulation time exceeds the u64 millisecond range")?;

        Ok(Self {
            order,
            recipe,
            command_time_limit_ms: u64::MAX - serial_duration,
            now: 0,
            powered,
            press_progress: powered.then_some(0),
            pressed: 0,
            arrivals: VecDeque::new(),
            waiting: 0,
            assembly_end: None,
            delivered: 0,
            completed_at: None,
            committed_end: 0,
        })
    }

    /// Inclusive upper bound for external inputs. Pure observations may go further.
    pub fn command_time_limit_ms(&self) -> u64 {
        self.command_time_limit_ms
    }

    pub fn now_ms(&self) -> u64 {
        self.now
    }

    pub fn completed_at_ms(&self) -> Option<u64> {
        self.completed_at
    }

    fn batches(&self) -> u64 {
        self.order.units / self.order.batch_units
    }

    /// Next machine or transport event. External input belongs to the caller.
    pub fn next_internal_event_ms(&self) -> Option<u64> {
        let press_end = self
            .press_progress
            .filter(|_| self.powered)
            .map(|progress| self.now + (self.recipe.press_batch_ms - progress));
        [press_end, self.arrivals.front().copied(), self.assembly_end]
            .into_iter()
            .flatten()
            .min()
    }

    /// Apply the final setting for this timestamp after completions and before
    /// allocation. A timestamp already observed is closed to additional commands.
    pub fn advance_to(
        &mut self,
        target_ms: u64,
        power_at_target: Option<bool>,
    ) -> Result<(), &'static str> {
        if target_ms < self.now {
            return Err("cannot move game time backwards");
        }
        if power_at_target.is_some() {
            if target_ms == self.now {
                return Err("commands must precede observation of their timestamp");
            }
            if target_ms > self.command_time_limit_ms {
                return Err("simulation time exceeds the u64 millisecond range");
            }
        }
        while self.now < target_ms {
            let end = self
                .next_internal_event_ms()
                .map_or(target_ms, |t| t.min(target_ms));
            if self.powered {
                if let Some(progress) = &mut self.press_progress {
                    *progress += end - self.now;
                }
            }
            self.now = end;
            self.complete_and_arrive();
            if end == target_ms {
                if let Some(powered) = power_at_target {
                    self.powered = powered;
                }
            }
            if self.powered && self.pressed < self.batches() {
                self.press_progress.get_or_insert(0);
            }
            if self.assembly_end.is_none() && self.waiting > 0 {
                self.waiting -= 1;
                self.assembly_end = Some(self.now + self.recipe.assembly_batch_ms);
            }
            debug_assert_eq!(
                self.pressed,
                self.arrivals.len() as u64
                    + self.waiting
                    + u64::from(self.assembly_end.is_some())
                    + self.delivered
            );
        }
        Ok(())
    }

    fn complete_and_arrive(&mut self) {
        if self.press_progress == Some(self.recipe.press_batch_ms) {
            self.press_progress = None;
            self.pressed += 1;
            let arrival = self.now + self.recipe.transport_ms;
            self.arrivals.push_back(arrival);
            self.committed_end = self.committed_end.max(arrival) + self.recipe.assembly_batch_ms;
        }
        if self.assembly_end == Some(self.now) {
            self.assembly_end = None;
            self.delivered += 1;
            if self.delivered == self.batches() {
                self.completed_at = Some(self.now);
            }
        }
        while self.arrivals.front() == Some(&self.now) {
            self.arrivals.pop_front();
            self.waiting += 1;
        }
    }

    /// Current promise, assuming no further commands. This does not advance
    /// production. In particular it cannot use the replay's future restoration.
    fn estimate(&self) -> Delivery {
        if let Some(t) = self.completed_at {
            return Delivery::At(t);
        }
        let remaining = self.batches() - self.pressed;
        if remaining == 0 {
            return Delivery::At(self.committed_end);
        }
        if !self.powered {
            return Delivery::PressPowerOff;
        }

        // FIFO recurrence F(k) = max(arrival(k), F(k-1)) + assembly.
        // The arrival times of unpressed batches form an arithmetic progression.
        // Its largest contribution is at the first or last batch.
        let a = self.recipe.assembly_batch_ms;
        let p = self.recipe.press_batch_ms;
        let progress = self
            .press_progress
            .expect("powered unfinished press holds a batch");
        let first_arrival = self.now + (p - progress) + self.recipe.transport_ms;
        let input_bound = first_arrival + a + (remaining - 1) * p.max(a);
        let backlog_bound = self.committed_end + remaining * a;
        Delivery::At(input_bound.max(backlog_bound))
    }

    pub fn snapshot(&self) -> Snapshot {
        let size = self.order.batch_units;
        Snapshot {
            at_ms: self.now,
            pressing: u64::from(self.press_progress.is_some()) * size,
            press_progress_ms: self.press_progress.unwrap_or_default(),
            press_powered: self.powered,
            pressed: self.pressed * size,
            in_transit: self.arrivals.len() as u64 * size,
            waiting: self.waiting * size,
            assembling: u64::from(self.assembly_end.is_some()) * size,
            delivered: self.delivered * size,
            delivery: self.estimate(),
        }
    }
}
