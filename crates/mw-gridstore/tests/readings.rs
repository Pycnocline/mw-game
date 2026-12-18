use mw_gridstore::*;

#[test]
fn tier_and_width_tables() {
    let caps = [15, 60, 240, 900, 2700, 9000, 27000, 81000];
    let rates = [10, 30, 90, 270, 810, 2430, 7290, 21870];
    for t in 0..=7 {
        assert_eq!(rated(t), rates[t as usize]);
        assert_eq!(cable_capacity(t), caps[t as usize]);
        if t > 0 {
            assert!(cable_capacity(t - 1) < cable_capacity(t));
            assert_eq!(transformer_capacity(t), rated(t))
        }
        for w in [1, 2, 4] {
            assert_eq!(port_cap(t, w), rated(t) * u64::from(w));
            assert_eq!(
                parallel_capacity(t, w),
                Some(cable_capacity(t) * u64::from(w))
            );
        }
    }
    assert_eq!(parallel_capacity(1, 3), None);
    assert!(!cable_tier_ok(1, 2));
}
#[test]
fn terminal_and_bus_bottlenecks_admit_only_whole_batches() {
    let cap = terminal_cap(6);
    let bus = busbar_capacity(2);
    assert_eq!(cap, 29_160);
    let a = bus_flow(cap, cap, bus, &[25_000, 4_160, 5_840]);
    assert_eq!(a.granted, [25_000, 4_160, 0]);
    assert_eq!(a.limit, BusLimit::TerminalA);
    assert_eq!(bus_flow(cap, cap, bus, &[25_000, 10_000]).bus_used, 25_000);
    let a = bus_flow(
        terminal_cap(4),
        terminal_cap(3),
        busbar_capacity(1),
        &[1000, 100, 80],
    );
    assert_eq!(
        (a.limit, a.granted),
        (BusLimit::TerminalB, vec![1000, 0, 80])
    );
    assert_eq!(bus_flow(4000, 4000, 3000, &[4000]).limit, BusLimit::Bus);
    assert_eq!([1, 2, 3].map(busbar_unlock_tier), [4, 6, 7]);
}
#[test]
fn remote_terminals_pay_separate_upkeep() {
    assert_eq!(
        remote_settle(15_000, 12_000),
        RemoteSettle {
            delivered: 10_000,
            a_draw: 10_200,
            b_upkeep: 200,
            b_deficit: 2_200,
            waiting: Some(RemoteWait::LinkFull)
        }
    );
    assert_eq!(
        remote_settle(5000, 3000),
        RemoteSettle {
            delivered: 3000,
            a_draw: 3200,
            b_upkeep: 200,
            b_deficit: 200,
            waiting: None
        }
    );
}
#[test]
fn switch_replays_the_hysteresis_band() {
    let mut s = Switch::new(4320, 3360);
    for t in 0..45 {
        assert!(!s.update(96 * t))
    }
    assert!(s.update(4320));
    for t in 1..20 {
        assert!(s.update(4320 - 48 * t))
    }
    let mut restored = Switch::decode(&s.encode()).unwrap();
    assert!(!restored.update(3360));
    let mut equal = Switch::new(10, 10);
    assert!(equal.chatter_warning());
    assert!(equal.update(10));
    assert!(equal.update(10));
}
#[test]
fn rolling_totals_include_fractional_buckets() {
    let mut m = Meter::new();
    m.record(10000, 30);
    m.record(5000, 15);
    let mut saved = Meter::decode(&m.encode()).unwrap();
    m.record(5000, 15);
    for _ in 0..50 {
        saved.record(100, 15)
    }
    assert_eq!(m, saved);
    assert_eq!(m.stat.total_units(Window::S10), 150);
    assert_eq!(m.stat.average_milli(Window::S10), 15000);
    assert_eq!(m.stat.total_units(Window::M1), 450);
    assert_eq!(m.stat.average_milli(Window::M1), 22500);
    let mut s = Stat::new();
    s.record(400, 7);
    s.record(600, 3);
    s.record(9500, 0);
    assert_eq!(s.total_mu(Window::S10), 1500);
    s.record(3_600_000, 19);
    assert_eq!(s.total_mu(Window::H1), 68_400_000);
    assert_eq!(s, Stat::decode(&s.encode()).unwrap());
}
