//! 终局 04 设计篇的验收样例。单位：每秒单位数即每毫秒毫单位数。
use mw_endgame::vault_tower::*;

const M: u64 = 1_000_000;

#[test]
fn capacities() {
    assert_eq!(capacity_units(1), 1_000_000_000);
    assert_eq!(capacity_units(3), 16_000_000_000);
    assert_eq!(capacity_units(8), 16_384_000_000_000);
}

#[test]
fn discharge_and_eta() {
    let mut t = Tower::new(2, 900 * M);
    assert_eq!(t.eta(5 * M, 8 * M), Eta::EmptyIn(300_000));
    let mut a = t.clone();
    a.step(300_000, 5 * M, 8 * M);
    assert_eq!(a.stored_milli(), 0);
    let f = a.step(1_000, 5 * M, 8 * M);
    assert_eq!(f.delivered_out, 5 * M * 1_000);
    // 每 7 毫秒推进与一次推进相同。
    let mut n = 0;
    while n + 7 <= 300_000 {
        t.step(7, 5 * M, 8 * M);
        n += 7;
    }
    t.step(300_000 - n, 5 * M, 8 * M);
    assert_eq!(t.stored_milli(), 0);
}

#[test]
fn charge_to_full() {
    let mut t = Tower::new(2, 3_700 * M);
    assert_eq!(t.eta(10 * M, 0), Eta::FullIn(30_000));
    t.step(30_000, 10 * M, 0);
    assert_eq!(t.stored_units(), 4_000 * M);
    let f = t.step(5_000, 10 * M, 0);
    assert_eq!(f.accepted_in, 0);
    assert_eq!(t.eta(10 * M, 0), Eta::Steady);
}

#[test]
fn full_tower_passes_through_demand() {
    let mut t = Tower::new(2, 4_000 * M);
    let f = t.step(1_000, 10 * M, 4 * M);
    assert_eq!(
        (f.accepted_in, f.delivered_out),
        (4 * M * 1_000, 4 * M * 1_000)
    );
    assert_eq!(t.stored_units(), 4_000 * M);
}

#[test]
fn add_remove_layers() {
    let mut t = Tower::new(2, 4_000 * M);
    t.add_layer().unwrap();
    assert_eq!((t.capacity(), t.stored_units()), (16_000 * M, 4_000 * M));
    t.step(100_000, 10 * M, 0);
    assert_eq!(t.stored_units(), 5_000 * M);
    assert_eq!(
        t.remove_layer(),
        Err(LayerError::Drain { units: 1_000 * M })
    );
    t.step(100_000, 0, 10 * M);
    assert_eq!(t.stored_units(), 4_000 * M);
    t.remove_layer().unwrap();
    assert_eq!(Tower::new(1, 0).remove_layer(), Err(LayerError::AtMin));
    assert_eq!(Tower::new(8, 0).add_layer(), Err(LayerError::AtMax));
}

#[test]
fn broken_structure_freezes() {
    let mut t = Tower::new(2, 900 * M);
    t.missing.push([1, 2, 3]);
    let f = t.step(10_000, 5 * M, 8 * M);
    assert_eq!(
        (f.accepted_in, f.delivered_out, t.stored_units()),
        (0, 0, 900 * M)
    );
    t.missing.clear();
    assert!(t.step(1_000, 5 * M, 8 * M).delivered_out > 0);
}

#[test]
fn window_average() {
    let mut t = Tower::new(2, 900 * M);
    t.step(30_000, 5 * M, 8 * M);
    assert_eq!(t.avg_net_per_s(), -3 * M as i64 * 1000);
}
