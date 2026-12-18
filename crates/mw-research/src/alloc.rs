use crate::{BenchInput, Compute, Lab, LabStep, Pause};

/// Finish offsets correspond to LabStep.finished and are relative to this call.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TimedStep {
    pub step: LabStep,
    pub offsets_ms: Vec<u64>,
    pub discarded_milli: u128,
}

impl Lab {
    /// Assumes the last observed sample inputs remain unchanged. New jobs are
    /// assumed ready until the first observation. Jobs ahead share the same clock.
    pub fn eta_ms(&self, bench: u32, compute_per_s: Compute) -> Option<u64> {
        if compute_per_s == 0 {
            return None;
        }
        let mut required = 0u128;
        for p in &self.queue {
            if p.sample_present {
                let cost = self.graph.nodes[&p.job.research].cost * 1000;
                required += u128::from(cost - p.job.progress_milli);
            }
            if p.job.bench == bench {
                return if p.sample_present {
                    required.div_ceil(compute_per_s.into()).try_into().ok()
                } else {
                    None
                };
            }
        }
        None
    }

    pub fn advance(
        &mut self,
        dt_ms: u64,
        compute_per_s: Compute,
        benches: &[BenchInput],
    ) -> LabStep {
        self.advance_timed(dt_ms, compute_per_s, benches).step
    }

    pub fn advance_timed(
        &mut self,
        dt_ms: u64,
        compute_per_s: Compute,
        benches: &[BenchInput],
    ) -> TimedStep {
        let input = u128::from(compute_per_s) * u128::from(dt_ms);
        let mut left = input;
        let mut step = LabStep {
            finished: Vec::new(),
            pauses: Vec::new(),
        };
        let mut offsets_ms = Vec::new();
        self.queue.retain_mut(|p| {
            let j = &mut p.job;
            let node = &self.graph.nodes[&j.research];
            p.sample_present = node.sample.is_none()
                || benches
                    .iter()
                    .find(|b| b.bench == j.bench)
                    .is_some_and(|b| b.sample_present);
            let reason = if self.done.contains(&j.research) {
                Pause::AlreadyDone
            } else if !self.graph.available(&j.research, &self.done) {
                Pause::NotAvailable
            } else if !p.sample_present {
                Pause::NoSample
            } else if left == 0 {
                Pause::NoCompute
            } else {
                Pause::None
            };
            if reason != Pause::None {
                step.pauses.push((j.bench, reason));
                return true;
            }
            // Transfer surplus milli-compute, including the final partial ms,
            // directly to the next ready bench. Only round the reported time.
            let remaining = node.cost * 1000 - j.progress_milli;
            if left < remaining.into() {
                j.progress_milli += left as u64;
                left = 0;
                return true;
            }
            left -= u128::from(remaining);
            offsets_ms.push((input - left).div_ceil(compute_per_s.into()) as u64);
            self.done.0.insert(j.research.clone());
            step.finished.push(j.research.clone());
            false
        });
        TimedStep {
            step,
            offsets_ms,
            discarded_milli: left,
        }
    }
}
