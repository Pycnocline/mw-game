//! Counters and zero-allocation running masks shared by parallel plant paths.
use mw_power::Wait;

/// Per-call counters. No timings or scheduler state enter the simulation.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ParallelStats {
    /// Accepted equal-power star allocations.
    pub star_solves: u64,
    /// Full-supply decisions for one or more radial networks.
    pub radial_solves: u64,
    /// Full stable shortest-path decisions, excluding local ring reroutes.
    pub mesh_solves: u64,
    /// Delegations to the original event driver.
    pub fallback_solves: u64,
    /// Time beyond the first potential batch completion in certified intervals.
    pub skipped_ms: u64,
    /// Number of interval advances committed to compact machine rows.
    pub dense_steps: u64,
}

impl ParallelStats {
    /// Accumulate counters from another segment or advance call.
    pub fn add(&mut self, other: Self) {
        self.star_solves += other.star_solves;
        self.radial_solves += other.radial_solves;
        self.mesh_solves += other.mesh_solves;
        self.fallback_solves += other.fallback_solves;
        self.skipped_ms += other.skipped_ms;
        self.dense_steps += other.dense_steps;
    }
}

/// Zero-allocation running mask for the common 0- or 1-batch machine.
#[derive(Default)]
pub(super) enum RunMask {
    #[default]
    Empty,
    One(bool),
    Many(Vec<bool>),
}

impl RunMask {
    pub(super) fn with_len(len: usize) -> Self {
        match len {
            0 => Self::Empty,
            1 => Self::One(false),
            n => Self::Many(vec![false; n]),
        }
    }

    pub(super) fn set(&mut self, idx: usize, ok: bool) {
        match self {
            Self::One(slot) if idx == 0 => *slot = ok,
            Self::Many(slots) => slots[idx] = ok,
            _ => unreachable!("running index out of bounds"),
        }
    }

    pub(super) fn extend_true(&mut self, count: usize) {
        if count == 0 {
            return;
        }
        match self {
            Self::Empty if count == 1 => *self = Self::One(true),
            Self::Empty => *self = Self::Many(vec![true; count]),
            Self::One(first) => {
                let mut v = Vec::with_capacity(1 + count);
                v.push(*first);
                v.resize(1 + count, true);
                *self = Self::Many(v);
            }
            Self::Many(slots) => slots.resize(slots.len() + count, true),
        }
    }

    pub(super) fn as_slice(&self) -> &[bool] {
        match self {
            Self::Empty => &[],
            Self::One(true) => &[true],
            Self::One(false) => &[false],
            Self::Many(slots) => slots.as_slice(),
        }
    }
}

pub(super) struct RowState {
    pub(super) running: RunMask,
    pub(super) starts: Option<u64>,
    pub(super) wait: Wait,
}
