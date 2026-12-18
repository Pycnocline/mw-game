use super::{run, Signal, PARKED, READY, STOP};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{mpsc, Barrier};
use std::thread;
use std::time::Duration;

// A broken shutdown or missed wake must fail the test instead of hanging CI.
fn bounded(test: impl FnOnce() + Send + 'static) {
    let (sender, receiver) = mpsc::channel();
    let handle = thread::spawn(move || {
        test();
        sender.send(()).unwrap();
    });
    receiver.recv_timeout(Duration::from_secs(10)).unwrap();
    handle.join().unwrap();
}

#[test]
fn one_participant_runs_on_the_caller_and_excludes_warmup() {
    let caller = thread::current().id();
    let mut seen = Vec::new();
    let job = |at| {
        assert_eq!(thread::current().id(), caller);
        seen.push(at);
        Ok(())
    };
    let times = run(vec![job], [16, 33, 50, 51].into_iter(), true).unwrap();
    assert_eq!(seen, [0, 16, 33, 50, 51]);
    assert_eq!(times.len(), 4);
}

#[test]
fn every_shard_finishes_before_any_shard_advances() {
    bounded(|| {
        let counts = [const { AtomicUsize::new(0) }; 33];
        let jobs = (0..4)
            .map(|id| {
                let counts = &counts;
                let mut next = 0;
                move |at: u64| {
                    assert_eq!(at, next);
                    next += 1;
                    let i = at as usize;
                    if i > 0 {
                        assert_eq!(counts[i - 1].load(Ordering::Acquire), 4);
                    }
                    if i % 4 == id {
                        thread::yield_now();
                    }
                    counts[i].fetch_add(1, Ordering::Release);
                    Ok(())
                }
            })
            .collect();
        let ticks = (1..counts.len()).map(|n| n as u64);
        assert!(run(jobs, ticks, false).unwrap().is_empty());
        assert!(counts.iter().all(|n| n.load(Ordering::Acquire) == 4));
    });
}

#[test]
fn a_registered_waiter_wakes_on_a_tick_or_shutdown() {
    bounded(|| {
        for at in [0, STOP] {
            let signal = Signal::new();
            thread::scope(|scope| {
                let waiter = scope.spawn(|| signal.after(READY));
                while signal.value.load(Ordering::Acquire) & PARKED == 0 {
                    thread::yield_now();
                }
                signal.publish(at);
                assert_eq!(waiter.join().unwrap(), at);
            });
        }
    });
}

#[test]
fn a_failed_participant_stops_the_others() {
    bounded(|| {
        for failing in 0..3 {
            let jobs = (0..3)
                .map(|id| {
                    move |at| {
                        assert!(at <= 2);
                        if id == failing && at == 2 {
                            return Err("step failed".to_owned());
                        }
                        Ok(())
                    }
                })
                .collect();
            let error = run(jobs, [1, 2, 3].into_iter(), false).unwrap_err();
            assert!(error.contains("step failed"));
        }
    });
}

#[test]
fn simultaneous_panics_are_joined_and_reported_in_worker_order() {
    bounded(|| {
        let rendezvous = Barrier::new(2);
        let jobs = (0..3)
            .map(|id| {
                let rendezvous = &rendezvous;
                move |at| {
                    if id != 0 && at == 1 {
                        rendezvous.wait();
                        panic!("worker {id}");
                    }
                    Ok(())
                }
            })
            .collect();
        let error = run(jobs, [1, 2].into_iter(), true).unwrap_err();
        assert_eq!(error, "worker 1 panicked");
    });
}

#[test]
fn timestamps_must_advance_and_leave_control_values_reserved() {
    bounded(|| {
        let bad = [[0, 1], [1, 1], [2, 1], [1, READY], [1, STOP], [1, PARKED]];
        for ticks in bad {
            for n in [1, 2] {
                let jobs = vec![|_| Ok(()); n];
                let error = run(jobs, ticks.into_iter(), true).unwrap_err();
                assert!(error.contains("invalid step time"));
            }
        }
    });
}
