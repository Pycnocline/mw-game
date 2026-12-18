//! Lockstep runner for a sustained replay. Each participant owns its slice.
//! The caller computes one slice, so a one-worker run has no dispatch cost.
#[cfg(test)]
mod tests;
use std::{
    hint::spin_loop,
    sync::{
        atomic::{AtomicU64, Ordering},
        Condvar, Mutex,
    },
    thread,
    time::Instant,
};

// Valid timestamps start at zero (warm-up) and are bounded to one day.
const PARKED: u64 = 1 << 63;
const READY: u64 = PARKED - 2;
const STOP: u64 = PARKED - 1;

// Separate writers must not invalidate each other's completion cache lines.
#[repr(align(128))]
struct Signal {
    value: AtomicU64,
    lock: Mutex<()>,
    changed: Condvar,
}

impl Signal {
    fn new() -> Self {
        Self {
            value: AtomicU64::new(READY),
            lock: Mutex::new(()),
            changed: Condvar::new(),
        }
    }

    fn publish(&self, at: u64) {
        if self.value.swap(at, Ordering::Release) & PARKED != 0 {
            let _guard = self.lock.lock().unwrap();
            self.changed.notify_all();
        }
    }

    fn after(&self, previous: u64) -> u64 {
        // Steps are back-to-back. Park on longer gaps, e.g. preemption or
        // checkpoint validation, without relying on scheduler timer resolution.
        for _ in 0..2048 {
            let value = self.value.load(Ordering::Acquire) & !PARKED;
            if value != previous {
                return value;
            }
            spin_loop();
        }
        let mut guard = self.lock.lock().unwrap();
        loop {
            // Set the wait flag and recheck in one operation. A publisher
            // racing with this transition must either be seen here or acquire
            // the mutex before waking all waiters, including late arrivals.
            let value = self.value.fetch_or(PARKED, Ordering::Acquire) & !PARKED;
            if value != previous {
                return value;
            }
            guard = self.changed.wait(guard).unwrap();
        }
    }
}

// Closing a publisher also releases readers on early return, partial startup
// or unwind. No participant has to reach a final barrier to shut down.
struct Close<'a>(&'a Signal);

impl Drop for Close<'_> {
    fn drop(&mut self) {
        self.0.publish(STOP);
    }
}

type Step = Result<(), String>;

pub(super) fn run(
    jobs: Vec<impl FnMut(u64) -> Step + Send>,
    ticks: impl ExactSizeIterator<Item = u64>,
    measure: bool,
) -> Result<Vec<u64>, String> {
    let mut jobs = jobs.into_iter();
    let mut local = jobs.next().expect("at least one worker");
    let mut times = Vec::with_capacity(if measure { ticks.len() } else { 0 });
    if jobs.len() == 0 {
        drive(ticks, &mut times, measure, local)?;
        return Ok(times);
    }

    let clock = Signal::new();
    let done: Vec<_> = (0..jobs.len()).map(|_| Signal::new()).collect();
    thread::scope(|scope| {
        let close = Close(&clock);
        let mut handles = Vec::new();
        for (id, (mut job, signal)) in jobs.zip(&done).enumerate() {
            let clock = &clock;
            let worker = thread::Builder::new()
                .spawn_scoped(scope, move || -> Step {
                    let _close = Close(signal);
                    let mut previous = READY;
                    loop {
                        let at = clock.after(previous);
                        if at == STOP {
                            return Ok(());
                        }
                        job(at)?;
                        signal.publish(at);
                        previous = at;
                    }
                })
                .map_err(|e| format!("cannot start worker {}: {e}", id + 1))?;
            handles.push(worker);
        }

        // Publish one timestamp to all shards. Never start the next step
        // until the slowest participant has acknowledged the current one.
        let mut previous = READY;
        let result = drive(ticks, &mut times, measure, |at| {
            clock.publish(at);
            local(at)?;
            for signal in &done {
                if signal.after(previous) != at {
                    return Err(format!("worker stopped at_ms={at}"));
                }
            }
            previous = at;
            Ok(())
        });
        drop(close);
        let mut workers = Ok(());
        for (id, handle) in handles.into_iter().enumerate() {
            // Join even after an error so no panicking worker is implicitly
            // joined by the scope while we are returning the first failure.
            workers = workers.and(match handle.join() {
                Ok(Ok(())) => Ok(()),
                Ok(Err(e)) => Err(format!("worker {}: {e}", id + 1)),
                Err(_) => Err(format!("worker {} panicked", id + 1)),
            });
        }
        workers.and(result)
    })?;
    Ok(times)
}

fn drive(
    ticks: impl Iterator<Item = u64>,
    times: &mut Vec<u64>,
    measure: bool,
    mut step: impl FnMut(u64) -> Step,
) -> Step {
    step(0)?;
    let mut previous = 0;
    for at in ticks {
        if at <= previous || at >= READY {
            return Err(format!("invalid step time {at} after {previous}"));
        }
        previous = at;
        if measure {
            let start = Instant::now();
            step(at)?;
            times.push(start.elapsed().as_nanos() as u64);
        } else {
            step(at)?;
        }
    }
    Ok(())
}
