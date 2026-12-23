//! Saving and restoring a running branch tree.

use super::fork::lock;
use super::TreeLink;
use crate::belt::{Line, LineState};
use crate::route::RoundRobin;
use crate::Stack;

/// Saved state of a run: every line, and every fork's held packet and rotation pointer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TreeState {
    pub lines: Vec<LineState>,
    pub forks: Vec<ForkState>,
}

/// Saved state of one fork.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ForkState {
    pub held: Option<Stack>,
    pub choice: Option<usize>,
    pub rotation: Option<u32>,
}

impl TreeLink {
    // Lines of a still run lag behind its clock.
    fn capture_line(&self, line: &Line) -> LineState {
        if self.still_until == 0 {
            return line.capture();
        }
        let mut line = line.clone();
        line.coast(self.now_ms - line.now_ms());
        line.capture()
    }

    /// Captures every line and fork.
    pub fn capture(&self) -> TreeState {
        TreeState {
            lines: self.lines.iter().map(|l| self.capture_line(l)).collect(),
            forks: self
                .forks
                .iter()
                .map(|(_, b)| {
                    let b = lock(b);
                    ForkState {
                        held: b.held,
                        choice: b.choice,
                        rotation: b.junction.rotation.last,
                    }
                })
                .collect(),
        }
    }

    /// Puts a captured state back. Fails when the shape differs.
    pub fn restore(&mut self, state: TreeState) -> Result<(), &'static str> {
        if state.lines.len() != self.lines.len() || state.forks.len() != self.forks.len() {
            return Err("tree shape mismatch");
        }
        self.rouse();
        for (line, s) in self.lines.iter_mut().zip(state.lines) {
            self.now_ms = self.now_ms.max(s.now_ms);
            line.restore(s)?;
        }
        for ((_, b), s) in self.forks.iter().zip(state.forks) {
            let mut b = lock(b);
            b.held = s.held;
            b.choice = s.choice.filter(|&c| c < b.free.len());
            b.junction.rotation = RoundRobin { last: s.rotation };
        }
        Ok(())
    }
}
