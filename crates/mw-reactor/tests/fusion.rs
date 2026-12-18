use mw_reactor::fusion::*;

fn recipe() -> Recipe {
    Recipe {
        in_a_ml: 10,
        in_b_ml: 10,
        time_ms: 2000,
        plasma_ml: 10,
    }
}
fn full() -> Ring {
    let mut r = Ring::new(0, recipe());
    r.advance(500_000, 5_000, 0, 0);
    assert_eq!(r.buffer_mu(), 2_200_000_000);
    r
}
#[test]
fn launch_threshold_is_inclusive_with_exact_overshoot() {
    let mut r = Ring::new(0, recipe());
    let a = r.advance(411_522, 4860, 10, 10);
    assert_eq!(a.grid_in_mu, 1_999_996_920);
    assert_eq!(r.buffer_mu(), 1_999_996_920);
    assert_eq!(a.state, RingState::Charging);
    let b = r.advance(1, 4860, 10, 10);
    assert_eq!(b.state, RingState::Running);
    assert_eq!(r.buffer_mu(), 2_000_001_780);
    let first = r.advance(1999, 4860, 10, 10);
    assert_eq!(first.plasma_ml_out, 0);
    assert_eq!(first.feed_a_used_ml, 10);
    assert_eq!(r.advance(1, 4860, 0, 0).plasma_ml_out, 10);
}

#[test]
fn power_loss_refill_and_resume_without_refeeding() {
    let mut r = full();
    assert_eq!(r.reserve_seconds(), 100);
    assert_eq!(r.advance(60_000, 0, 0, 0).state, RingState::Running);
    assert_eq!(r.buffer_mu(), 2_080_000_000);
    assert_eq!(r.reserve_seconds(), 40);
    r.advance(41_958, 5000, 0, 0);
    assert!(r.buffer_mu() < 2_200_000_000);
    r.advance(1, 5000, 0, 0);
    assert_eq!(r.buffer_mu(), 2_200_000_000);
    r.advance(1234, 5000, 1000, 1000);
    let a = r.advance(100_000, 0, 1000, 1000);
    assert_eq!(a.state, RingState::Paused);
    assert_eq!(r.buffer_mu(), 2_000_000_000);
    assert_eq!(r.progress_mu(), 1234 * 2000);
    let mut paused = Ring::decode(&r.encode()).unwrap();
    paused.advance(50_000, 0, 0, 0);
    assert_eq!(r, paused);
    let a = paused.advance(766, 5000, 0, 0);
    assert_eq!(a.plasma_ml_out, 10);
    assert_eq!(a.feed_a_used_ml, 0);
    assert_eq!(a.state, RingState::Running);
}

#[test]
fn steady_state_net_and_turbine_credit() {
    let mut ring = full();
    let a = ring.advance(60_000, 4860, 300, 300);
    assert_eq!(
        (a.feed_a_used_ml, a.feed_b_used_ml, a.plasma_ml_out),
        (300, 300, 300)
    );
    assert_eq!(a.grid_in_mu, 120_000_000);
    let mut turbine = PLASMA_TURBINE;
    let (out, used) = turbine.advance(60_000, 300);
    assert_eq!((out, used), (216_000_000, 300));
    assert_eq!(out - a.grid_in_mu, 96_000_000);
    assert_eq!(turbine.advance(1, 1), (4860, 1));
    let mut resumed = Turbine::decode(&turbine.encode()).unwrap();
    assert_eq!(resumed.advance(1000, 0), (720_000 - 4860, 0));
}
