//! 自动补单和第三方分配器的窗口准入边界。
use super::*;

#[test]
fn automatic_orders_enable_residency_after_first_dispatch() {
    let mut pair = Pair::new(1000);
    for p in pair.both() {
        p.machine_mut(0).cancel_order();
    }
    pair.policy = Arc::new(|_, _| Some((stamp(), 10)));
    pair.advance(1);
    pair.advance(2);
    assert!(pair.resident.plant.can_defer_step(1));
    pair.advance(22);
    pair.check();
}

#[test]
fn paged_allocation_alone_does_not_permit_cross_frame_reuse() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    struct Counted(Arc<AtomicUsize>);
    impl Allocator for Counted {
        fn supports_scheduled_flow(&self) -> bool {
            true
        }
        fn allocate(&self, input: &AllocInput) -> Allocation {
            self.0.fetch_add(1, Ordering::Relaxed);
            FlowAllocator.allocate(input)
        }
    }
    let calls = Arc::new(AtomicUsize::new(0));
    let mut f = factory(1000, Box::new(Counted(calls.clone())));
    let policy: Arc<OrderSelector> = Arc::new(|_, _| None);
    f.tick_indexed(1, &Reverse, &policy, |_| {}).unwrap();
    let first = calls.load(Ordering::Relaxed);
    f.tick_indexed(2, &Reverse, &policy, |_| {}).unwrap();
    assert!(first > 0 && calls.load(Ordering::Relaxed) > first);
    assert!(!f.plant.can_defer_step(1));
}

type Grants = Arc<std::sync::Mutex<Vec<(u64, Vec<u64>)>>>;

struct Alternating {
    grants: Grants,
}

impl PowerClient for Alternating {
    fn requests(&self, now: u64) -> Vec<LoadReq> {
        let demand = if (13..16).contains(&now) { 10 } else { 20 };
        (0..now % 3)
            .map(|i| LoadReq {
                id: 99,
                port: Port {
                    node: 1 + i as usize,
                    tier: 7,
                    width: 1,
                    seq: 2000 + i as u32,
                },
                min_tier: 0,
                demand,
            })
            .collect()
    }

    fn next_event_ms(&self, now: u64) -> Option<u64> {
        Some(now + 1)
    }

    fn step(&mut self, now: u64, grants: &[u64]) {
        self.grants.lock().unwrap().push((now, grants.to_vec()));
    }
}

#[test]
fn general_schedule_updates_external_grants_between_active_and_starting_batches() {
    let mut pair = Pair::new(4000);
    let traces = [Grants::default(), Grants::default()];
    for (p, trace) in pair.both().into_iter().zip(&traces) {
        p.add_client(Box::new(Alternating {
            grants: Arc::clone(trace),
        }));
    }
    for (t, power) in [
        (1, FULL),
        (4, FULL - 400),
        (10, 0),
        (12, 17_003),
        (17, FULL),
        (23, FULL - 900),
        (34, FULL),
    ] {
        for p in pair.both() {
            p.grid_mut().set_free_output(0, power);
        }
        pair.advance(t);
        pair.check();
        assert_eq!(*traces[0].lock().unwrap(), *traces[1].lock().unwrap());
    }
}
