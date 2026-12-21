use mw_gates::{PlotAllocations, PLOT_LIMIT};

#[test]
fn assignments_are_sequential_stable_and_survive_reload() {
    let mut a = PlotAllocations::default();
    assert!(a.is_empty());
    assert_eq!(
        (a.assign(70), a.assign(5), a.assign(70)),
        (Some(0), Some(1), Some(0))
    );
    let mut b = PlotAllocations::decode(&a.encode()).unwrap();
    assert_eq!(a, b);
    assert_eq!((b.get(5), b.get(9), b.assign(9)), (Some(1), None, Some(2)));
}

#[test]
fn damaged_records_and_overflow_are_refused() {
    let mut a = PlotAllocations::default();
    for p in 0..u64::from(PLOT_LIMIT) {
        assert!(a.assign(p).is_some());
    }
    assert_eq!(a.assign(u64::MAX), None);
    assert_eq!(a.assign(3), Some(3));
    let mut two = PlotAllocations::default();
    two.assign(1);
    two.assign(2);
    let good = two.encode();
    assert!(PlotAllocations::decode(&good[..good.len() - 1]).is_err());
    let mut same = good.clone();
    let last = same.len() - 4;
    same[last..].copy_from_slice(&0u32.to_le_bytes());
    assert!(PlotAllocations::decode(&same).is_err());
}
