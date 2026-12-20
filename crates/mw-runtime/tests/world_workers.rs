//! 本局预算、共享派发及生物跨区增量的串并行对照。

use mw_runtime::profile::WorldProfile;
use mw_runtime::{ActorBook, ActorPose, ActorSpec, Handle, Residency, ThreadBudget, WorldWorkers};
use std::collections::BTreeMap;

fn workers(test: bool, sim: usize) -> WorldWorkers {
    let profile = if test {
        WorldProfile::test()
    } else {
        WorldProfile::stable()
    };
    WorldWorkers::new(
        &profile,
        ThreadBudget {
            sim,
            chunks: 0,
            reserved: 0,
        },
    )
    .unwrap()
}

#[test]
fn actual_worker_count_and_serial_fallback_follow_profile() {
    for (test, req, expected) in [(false, 8, 1), (true, 0, 1), (true, 1, 1), (true, 4, 4)] {
        let w = workers(test, req);
        assert_eq!(
            w.budget(),
            ThreadBudget {
                sim: expected,
                chunks: 1,
                reserved: 1
            }
        );
        assert_eq!(w.pool().is_some(), expected > 1);
        let caller = std::thread::current().id();
        let mut ran = [false; 64];
        w.clone().par().each(&mut ran, |slot| {
            assert_eq!(std::thread::current().id() == caller, expected == 1);
            *slot = true;
        });
        assert!(ran.into_iter().all(|v| v));
    }
}

#[test]
fn passive_motion_preserves_chunk_indices_remainders_and_delta_order() {
    let spec = ActorSpec {
        half_width_mm: 300,
        height_mm: 800,
        speed_mm_s: 1403,
        residency: Residency::Persistent,
    };
    let mut initial = ActorBook::new();
    let specs = BTreeMap::from([(Handle(0), spec)]);
    for i in -160..160 {
        initial.spawn(
            Handle(u32::from(i == 0)),
            spec,
            ActorPose {
                pos_mm: [i * 16000 - 1, i * 500, -1],
                vel_mm_s: [0; 3],
                yaw_mdeg: 0,
            },
            0,
        );
    }
    for sim in [1, 2, 4, 8] {
        let w = workers(true, sim);
        let (mut serial, mut parallel) = (initial.clone(), initial.clone());
        for ms in 0..101 {
            let expected = serial.step_passive(ms, 1, 77, &specs);
            let actual = parallel.step_passive_with(ms, 1, 77, &specs, w.par());
            assert_eq!(actual, expected, "threads={sim} ms={ms}");
            assert_eq!(parallel, serial, "threads={sim} ms={ms}");
        }
        let mut jump = initial.clone();
        jump.step_passive_with(0, 101, 77, &specs, w.par());
        assert_eq!(jump, serial);
        let chunk = serial.get(7).unwrap().pose.chunk();
        assert_eq!(parallel.unload_chunk(chunk), serial.unload_chunk(chunk));
        assert_eq!(
            parallel.step_passive_with(101, 8201, 77, &specs, w.par()),
            serial.step_passive(101, 8201, 77, &specs)
        );
        assert_eq!(parallel.load_chunk(chunk), serial.load_chunk(chunk));
        assert_eq!(parallel, serial);
    }
}
