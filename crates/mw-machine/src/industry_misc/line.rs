//! Assembly line: segments in a row, each with its own input and room for one
//! batch. A segment short of material stalls only itself and what is behind it.

/// Why a segment is not moving.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Blocker {
    /// The segment waiting to receive has too little of its own input.
    MissingInput,
    /// The next segment still holds a batch.
    NextFull,
}

/// One segment: its own input stock, what one batch takes, and at most one batch.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Segment {
    /// Units of this segment's input on hand.
    pub stock: u64,
    /// Units one batch takes in this segment.
    pub per_batch: u64,
    /// Whether a batch sits in the segment.
    pub holds: bool,
}

/// A line of segments; batches enter at the first and leave at the last.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
    /// Segments in order.
    pub segments: Vec<Segment>,
    delivered: u64,
}

impl Line {
    /// A line whose segment `i` takes `per_batch[i]` per batch, all empty.
    pub fn new(per_batch: &[u64]) -> Self {
        Self {
            segments: per_batch
                .iter()
                .map(|&p| Segment {
                    stock: 0,
                    per_batch: p,
                    holds: false,
                })
                .collect(),
            delivered: 0,
        }
    }

    /// Batches that left the last segment.
    pub fn delivered(&self) -> u64 {
        self.delivered
    }

    /// Batches inside the line.
    pub fn in_progress(&self) -> usize {
        self.segments.iter().filter(|s| s.holds).count()
    }

    /// One hand-off step, from the end backwards: the last segment delivers,
    /// each held batch moves on if the next is free and has its material, and
    /// the first segment starts a batch if it has material. A step is a count,
    /// not a duration.
    pub fn step(&mut self) {
        let n = self.segments.len();
        if n == 0 {
            return;
        }
        if self.segments[n - 1].holds {
            self.segments[n - 1].holds = false;
            self.delivered += 1;
        }
        for i in (0..n - 1).rev() {
            if self.segments[i].holds && self.can_take(i + 1) {
                self.segments[i].holds = false;
                self.take(i + 1);
            }
        }
        if self.can_take(0) {
            self.take(0);
        }
    }

    fn can_take(&self, i: usize) -> bool {
        let s = &self.segments[i];
        !s.holds && s.stock >= s.per_batch
    }

    fn take(&mut self, i: usize) {
        let s = &mut self.segments[i];
        s.stock -= s.per_batch;
        s.holds = true;
    }

    /// The first stalled batch and why, for the order terminal; `None` if every
    /// held batch can move on.
    pub fn blocker(&self) -> Option<(usize, Blocker)> {
        (0..self.segments.len().saturating_sub(1)).find_map(|i| {
            if !self.segments[i].holds {
                return None;
            }
            let next = &self.segments[i + 1];
            if next.holds {
                Some((i, Blocker::NextFull))
            } else if next.stock < next.per_batch {
                Some((i, Blocker::MissingInput))
            } else {
                None
            }
        })
    }
}
