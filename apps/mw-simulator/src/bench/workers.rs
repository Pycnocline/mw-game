use super::pool;
use super::{Replay, Workload};

fn ticks(tps: u64, duration: u64) -> impl ExactSizeIterator<Item = u64> {
    let steps = (duration * tps).div_ceil(1000);
    (0..steps as usize).map(move |i| ((i as u64 + 1) * 1000 / tps).min(duration))
}

// Keep the reference cursors at event boundaries. Intermediate observations
// advance disposable copies, so a tick-dependent error cannot contaminate
// the reference for the following comparisons.
fn events(reference: &mut [Replay], at: u64) -> Result<Vec<Replay>, String> {
    let mut observed = Vec::with_capacity(reference.len());
    for line in reference {
        while let Some(event) = line.next_event_ms().filter(|&t| t <= at) {
            line.advance_to(event)?;
        }
        let mut sample = line.clone();
        sample.advance_to(at)?;
        observed.push(sample);
    }
    Ok(observed)
}

fn advance(lines: &mut [Replay], offset: usize, at: u64) -> Result<(), String> {
    for (i, line) in lines.iter_mut().enumerate() {
        line.advance_to(at)
            .map_err(|e| format!("line={} at_ms={at}: {e}", offset + i))?;
    }
    Ok(())
}

struct Validator<'a> {
    workload: &'a Workload<'a>,
    reference: Vec<Replay>,
    probes: &'a [u64],
    offset: usize,
}

impl Validator<'_> {
    fn step(&mut self, lines: &mut [Replay], at: u64) -> Result<(), String> {
        // Observe off-grid checkpoints on copies so the actual tick schedule
        // remains identical to the timed run.
        while let Some((&probe, rest)) = self.probes.split_first() {
            if probe > at {
                break;
            }
            self.probes = rest;
            if probe < at {
                let mut copy = lines.to_vec();
                advance(&mut copy, self.offset, probe)?;
                let expected = events(&mut self.reference, probe)?;
                self.workload.check(&copy, self.offset, &expected, probe)?;
            }
        }
        advance(lines, self.offset, at)?;
        let expected = events(&mut self.reference, at)?;
        self.workload.check(lines, self.offset, &expected, at)
    }
}

pub(super) fn execute(
    workload: &Workload,
    tps: u64,
    threads: usize,
    verify: bool,
) -> Result<Vec<u64>, String> {
    let mut lines: Vec<_> = workload
        .starts
        .iter()
        .cycle()
        .take(workload.lines)
        .cloned()
        .collect();
    let phase = if verify { "verify" } else { "measure" };
    let context = |e| format!("{phase} tps={tps} workers={threads} {e}");
    let mut remaining = lines.as_mut_slice();
    let mut jobs = Vec::with_capacity(threads);
    for id in 0..threads {
        let offset = id * workload.lines / threads;
        let end = (id + 1) * workload.lines / threads;
        let (shard, rest) = remaining.split_at_mut(end - offset);
        remaining = rest;
        let mut validator = verify.then(|| Validator {
            workload,
            reference: workload.starts.clone(),
            probes: &workload.probes,
            offset,
        });
        jobs.push(move |at| match &mut validator {
            Some(check) => check.step(shard, at),
            None => advance(shard, offset, at),
        });
    }
    let outcome = pool::run(jobs, ticks(tps, workload.duration_ms), !verify).map_err(context)?;
    // Re-check the measured final states outside the stopwatch.
    if !verify {
        let mut reference = workload.starts.clone();
        let expected = events(&mut reference, workload.duration_ms).map_err(context)?;
        workload
            .check(&lines, 0, &expected, workload.duration_ms)
            .map_err(context)?;
    }
    Ok(outcome)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reference_cursors_only_visit_events() {
        let fixture = crate::Fixture::parse(crate::EXAMPLE).unwrap();
        let mut reference = [fixture.start(&fixture.cases[0]).unwrap()];
        let sample = events(&mut reference, 10_016).unwrap();
        assert_eq!(sample[0].now_ms(), 10_016);
        assert_eq!(reference[0].now_ms(), 10_000);
    }

    #[test]
    fn integer_time_never_drifts_and_truncates_final_step() {
        assert_eq!(ticks(60, 51).collect::<Vec<_>>(), [16, 33, 50, 51]);
        for tps in super::super::RATES {
            let times: Vec<_> = ticks(tps, 60001).collect();
            assert_eq!(times.len() as u64, tps * 60 + 1);
            assert_eq!(times[times.len() - 2..], [60000, 60001]);
        }
    }
}
