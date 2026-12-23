//! Passing time in a run where nothing arrives anywhere: an empty one, or one whose
//! cargo is all between two segment ends. Costs one look at the source instead of a
//! full round over every line and fork, and nothing at all while the root line is taken:
//! then the run is still until its next packet arrives somewhere.

use super::fork::{lock, Ref};
use super::TreeLink;
use crate::belt::Line;
use crate::net_tree::{End, Start};
use crate::store::Nothing;

impl TreeLink {
    /// How long nothing can move and no store is asked for anything, whatever happens
    /// outside: the root line does not pull, no fork holds a packet and no packet waits.
    /// Zero when something may move at the next call.
    pub(super) fn still_point(&self) -> u64 {
        #[cfg(test)]
        if self.in_full {
            return 0;
        }
        let Some(root) = self.segs.iter().position(|s| s.from == Start::Root) else {
            return 0;
        };
        let quiet = |l: &Line| l.now_ms() == self.now_ms && l.quiet_for(0);
        if (self.pump.is_none() && self.lines[root].entry_free())
            || !self.lines.iter().all(quiet)
            || self.forks.iter().any(|f| lock(&f.1).held.is_some())
        {
            return 0;
        }
        let next = self.lines.iter().filter_map(Line::next_event_ms).min();
        next.unwrap_or(u64::MAX)
    }

    /// Ends stillness, bringing the lines up to the clock. Says whether the run was still.
    /// Whoever changes cargo or the pump calls this first.
    pub(super) fn rouse(&mut self) -> bool {
        if self.still_until == 0 {
            return false;
        }
        self.still_until = 0;
        for line in &mut self.lines {
            line.coast(self.now_ms - line.now_ms());
        }
        true
    }

    /// Goes to `now` if no packet moves until then, and says whether it did. On
    /// `false` the caller goes the long way; a packet that entered the root line
    /// here would have entered it there, at the same time.
    pub(super) fn coast_to(&mut self, now: u64) -> bool {
        #[cfg(test)]
        if self.in_full {
            return false;
        }
        let dt = now.saturating_sub(self.now_ms);
        let quiet = |l: &Line| l.now_ms() == self.now_ms && l.quiet_for(dt);
        if !self.lines.iter().all(quiet) || self.forks.iter().any(|f| lock(&f.1).held.is_some()) {
            return false;
        }
        // A hand-built tree without a root line has no source to look at.
        let Some(root) = self.segs.iter().position(|s| s.from == Start::Root) else {
            return false;
        };
        if self.pump.is_none() && self.lines[root].entry_free() {
            let mut src = Ref(self.source.clone());
            let target = match (self.lines[root].limit, self.segs[root].to) {
                (Some(_), End::Target(_)) => Some(self.segs[root].sink),
                _ => None,
            };
            match target {
                Some(k) => {
                    let dst = Ref(self.targets[k].clone());
                    self.lines[root].pull(&mut src, &dst);
                }
                None => self.lines[root].pull(&mut src, &Nothing),
            }
            if !self.lines[root].entry_free() {
                return false;
            }
        }
        for line in &mut self.lines {
            line.coast(dt);
        }
        self.now_ms += dt;
        true
    }
}

#[cfg(test)]
mod tests;
