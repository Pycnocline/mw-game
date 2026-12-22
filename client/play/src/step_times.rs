//! How long each part of the last game step took, for the frame probe.
//!
//! The game logic does not know about the probe: it only keeps the wall time of
//! its own parts of the step, and the window layer reads them once a frame and
//! reports them. A part that scans too much shows up by name instead of
//! hiding inside one "update" number.

use std::time::{Duration, Instant};

/// Wall time of the named parts of the last step, in the order they ran.
#[derive(Default)]
pub struct StepTimes {
    parts: Vec<(&'static str, Duration)>,
    mark: Option<Instant>,
}

impl StepTimes {
    /// Starts a new step.
    pub(crate) fn begin(&mut self) {
        self.parts.clear();
        self.mark = Some(Instant::now());
    }

    /// Ends the part that began at the previous mark and starts the next one.
    pub(crate) fn lap(&mut self, name: &'static str) {
        let now = Instant::now();
        if let Some(mark) = self.mark.replace(now) {
            self.parts.push((name, now - mark));
            mw_trace::past(name, mark, now);
        }
    }

    /// 记录子阶段，保留外层的端到端耗时。每帧每种阶段只报一次。
    #[cfg(feature = "factory")]
    pub(crate) fn substeps(&mut self) -> impl FnMut(&'static str) + '_ {
        let mut last = Instant::now();
        let first = self.parts.len();
        move |name| {
            let now = Instant::now();
            let dt = now - last;
            mw_trace::past(name, last, now);
            last = now;
            if let Some((_, sum)) = self.parts[first..].iter_mut().find(|(n, _)| *n == name) {
                *sum += dt;
            } else {
                self.parts.push((name, dt));
            }
        }
    }

    /// The parts of the last step. Entries prefixed with `industry.` are included in `industry`.
    pub fn parts(&self) -> &[(&'static str, Duration)] {
        &self.parts
    }
}

impl crate::game::VoxelGame {
    /// How long each part of the last step took, for the frame probe.
    pub fn step_times(&self) -> &[(&'static str, Duration)] {
        self.times.parts()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn laps_are_named_in_order_and_a_new_step_starts_clean() {
        let mut t = StepTimes::default();
        t.begin();
        t.lap("a");
        std::thread::sleep(Duration::from_millis(2));
        t.lap("b");
        let names: Vec<_> = t.parts().iter().map(|p| p.0).collect();
        assert_eq!(names, ["a", "b"]);
        assert!(t.parts()[1].1 >= Duration::from_millis(2));
        t.begin();
        assert!(t.parts().is_empty());
    }
}
