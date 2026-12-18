use std::collections::VecDeque;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResumePlan {
    UpToDate,
    Deltas { from: u64, to: u64 },
    Full { version: u64, reason: FullReason },
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FullReason {
    TooOld,
    FromFuture,
    SnapshotSmaller,
}

/// Only a contiguous suffix is usable. The host retains the corresponding data.
pub(crate) struct VersionLog {
    head: u64,
    cap: usize,
    sizes: VecDeque<u64>,
}

impl VersionLog {
    pub fn new(cap: usize) -> Self {
        Self {
            head: 0,
            cap,
            sizes: VecDeque::new(),
        }
    }
    pub fn record(&mut self, version: u64, bytes: u64) {
        if version <= self.head {
            return;
        }
        if version - self.head != 1 {
            self.sizes.clear();
        }
        self.head = version;
        if self.cap > 0 {
            if self.sizes.len() == self.cap {
                self.sizes.pop_front();
            }
            self.sizes.push_back(bytes);
        }
    }
    pub fn plan(&self, from: u64, snapshot: u64) -> ResumePlan {
        let full = |reason| ResumePlan::Full {
            version: self.head,
            reason,
        };
        if from > self.head {
            return full(FullReason::FromFuture);
        }
        if from == self.head {
            return ResumePlan::UpToDate;
        }
        let count = self.head - from;
        if count > self.sizes.len() as u64 {
            return full(FullReason::TooOld);
        }
        let mut budget = snapshot;
        for bytes in self.sizes.iter().rev().take(count as usize) {
            let Some(left) = budget.checked_sub(*bytes) else {
                return full(FullReason::SnapshotSmaller);
            };
            budget = left;
        }
        ResumePlan::Deltas {
            from,
            to: self.head,
        }
    }
}
