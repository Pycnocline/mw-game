//! Passing time in a run where nothing arrives anywhere: an empty one, or one whose
//! cargo is all between two segment ends. Costs one look at the source instead of a
//! full round over every line and fork.

use super::fork::{lock, Ref};
use super::TreeLink;
use crate::net_tree::{End, Start};
use crate::store::Nothing;

impl TreeLink {
    /// Goes to `now` if no packet moves until then, and says whether it did. On
    /// `false` the caller goes the long way; a packet that entered the root line
    /// here would have entered it there, at the same time.
    pub(super) fn coast_to(&mut self, now: u64) -> bool {
        #[cfg(test)]
        if self.in_full {
            return false;
        }
        let dt = now.saturating_sub(self.now_ms);
        let quiet = |l: &crate::belt::Line| l.now_ms() == self.now_ms && l.quiet_for(dt);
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
                (Some(_), End::Target(_)) => self.target_index(root),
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
