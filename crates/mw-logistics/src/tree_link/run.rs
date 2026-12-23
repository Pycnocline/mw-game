//! Moving a run through its events, one instant at a time.

use super::fork::{lock, ForkIn, ForkOut, Ref};
use super::TreeLink;
use crate::belt::Line;
use crate::net_tree::End;
use crate::store::{ItemStore, Nothing};
use crate::Stack;

impl TreeLink {
    /// Moves every line to `t` in segment order, then lets cargo settle across forks at `t`.
    fn step_to(&mut self, t: u64) {
        let mut before = self.in_transit();
        let mut held = self.held();
        for _ in 0..=self.segs.len() {
            // Downstream first: a line that has been idle must reach `t` before upstream cargo
            // arrives at `t`, or it would take that cargo as if it had been waiting since its old
            // clock and the trip would depend on how often the tree is stepped.
            for i in (0..self.segs.len()).rev() {
                self.refresh_free();
                self.step_line(i, t);
            }
            let (count, now_held) = (self.in_transit(), self.held());
            if count == before && now_held == held {
                break;
            }
            (before, held) = (count, now_held);
        }
        self.now_ms = t;
    }

    fn step_line(&mut self, i: usize, t: u64) {
        let seg = &self.segs[i];
        let dt = t.saturating_sub(self.lines[i].now_ms());
        let (mut root, mut fork);
        let src: &mut dyn ItemStore = match seg.exit {
            None if self.pump.is_some() => &mut Nothing,
            None => {
                root = Ref(self.source.clone());
                &mut root
            }
            Some((k, exit)) => {
                fork = ForkOut(self.forks[k].1.clone(), exit);
                &mut fork
            }
        };
        let (mut target, mut next);
        let dst: &mut dyn ItemStore = match seg.to {
            End::Fork(_) => {
                next = ForkIn(self.forks[seg.sink].1.clone());
                &mut next
            }
            End::Target(_) => {
                target = Ref(self.targets[seg.sink].clone());
                &mut target
            }
        };
        self.lines[i].advance(dt, src, dst);
    }

    /// What every fork holds. One fork, the common case, needs no allocation.
    fn held(&self) -> (Option<Stack>, Vec<Option<Stack>>) {
        let mut forks = self.forks.iter().map(|f| lock(&f.1).held);
        (forks.next().flatten(), forks.collect())
    }

    pub(super) fn advance_to(&mut self, now: u64) {
        if now < self.still_until {
            self.now_ms = self.now_ms.max(now);
            return;
        }
        let was_still = self.rouse();
        if !self.coast_to(now) {
            // Settle first: cargo that became available since the last call starts moving now,
            // which creates the events the loop below walks through. In a run that was still
            // nothing could have.
            if !was_still {
                self.step_to(self.now_ms);
            }
            while let Some(t) = self.next_event().filter(|&t| t <= now) {
                self.step_to(t);
            }
            self.step_to(now.max(self.now_ms));
        }
        self.still_until = self.still_point();
    }

    pub(super) fn next_event(&self) -> Option<u64> {
        if self.still_until > 0 {
            return Some(self.still_until).filter(|&t| t < u64::MAX);
        }
        self.lines
            .iter()
            .filter_map(Line::next_event_ms)
            .filter(|&t| t > self.now_ms)
            .min()
    }
}
