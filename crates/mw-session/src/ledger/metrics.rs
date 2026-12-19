//! Host diagnostics only. No wall clock in operation admission or simulation.
use super::{Inner, LedgerConfig, ReceiptLedger};
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Mutex, MutexGuard, TryLockError};

/// Current logical charge and cumulative counters. Sample after a run for exact totals.
#[derive(Debug, Default, Clone, Copy)]
pub struct ReceiptStats {
    pub bytes: usize,
    pub max_player_bytes: usize,
    pub hits: u64,
    pub stale: u64,
    pub evictions: u64,
    pub inserts: u64,
    pub shares: u64,
    pub locks: u64,
    pub contended: u64,
    pub wait_ns: u64,
}

#[derive(Default)]
pub(super) struct Metrics {
    clock: Option<fn() -> u64>,
    pub(crate) hits: AtomicU64,
    pub(crate) stale: AtomicU64,
}

impl ReceiptLedger {
    /// Enable timing of contested acquisitions with a monotonic host clock in nanoseconds.
    pub fn with_clock(cfg: LedgerConfig, clock: fn() -> u64) -> Arc<Self> {
        Arc::new(Self {
            cfg,
            inner: Mutex::default(),
            metrics: Metrics {
                clock: Some(clock),
                ..Default::default()
            },
        })
    }

    pub(super) fn lock(&self) -> MutexGuard<'_, Inner> {
        let mut guard = match self.inner.try_lock() {
            Ok(g) => g,
            Err(TryLockError::Poisoned(e)) => e.into_inner(),
            Err(TryLockError::WouldBlock) => {
                let start = self.metrics.clock.map(|now| now());
                let mut g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
                if let (Some(now), Some(start)) = (self.metrics.clock, start) {
                    g.wait_ns += now().saturating_sub(start);
                }
                g.contended += 1;
                g
            }
        };
        guard.locks += 1;
        guard
    }

    /// Reading diagnostics does not count as a measured request or acquisition.
    pub fn stats(&self) -> ReceiptStats {
        let g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        ReceiptStats {
            bytes: g.budget.total as usize,
            max_player_bytes: g.players.max_bytes(),
            hits: self.metrics.hits.load(Relaxed),
            stale: self.metrics.stale.load(Relaxed),
            evictions: g.budget.evictions,
            inserts: g.budget.inserts,
            shares: g.budget.shared_hits,
            locks: g.locks,
            contended: g.contended,
            wait_ns: g.wait_ns,
        }
    }

    pub(crate) fn record(&self, outcome: &crate::Admit) {
        let counter = match outcome {
            crate::Admit::Replay(_) => &self.metrics.hits,
            crate::Admit::Stale { .. } => &self.metrics.stale,
            _ => return,
        };
        counter.fetch_add(1, Relaxed);
    }
}
