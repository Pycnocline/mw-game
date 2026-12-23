use mw_chronicle::*;
use mw_coord::coord;
const M: u64 = 60_000;
const H: u64 = 60 * M;

fn change(at_ms: u64, x: i32, block: u32) -> Change {
    Change {
        base: 1,
        at_ms,
        x: coord(x),
        y: 64,
        z: 5,
        block,
    }
}
fn snapshot(at_ms: u64, id: u64) -> Snapshot {
    Snapshot { base: 1, at_ms, id }
}

#[test]
fn minute_last_write_and_tie_order() {
    let mut c = Chronicle::default();
    let removed = change(40_000, 5, 0);
    let next = change(70_000, 5, 9);
    for v in [change(10_000, 5, 7), removed, next] {
        c.record(v).unwrap();
    }
    assert_eq!(c.len(1), 2);
    assert_eq!(c.query(1, 0, 100_000), [removed, next]);
    let other = change(70_000, 6, 8);
    let last = change(70_000, 5, 2);
    c.record(other).unwrap();
    c.record(last).unwrap();
    assert_eq!(c.query(1, 70_000, 70_000), [other, last]);
    assert_eq!(c.query(1, 0, 70_000), [removed, other, last]);
    assert!(c.query(1, 70_000, 69_999).is_empty());
}

#[test]
fn latest_snapshot_and_exclusive_start() {
    let mut c = Chronicle::default();
    c.add_snapshot(snapshot(0, 1)).unwrap();
    c.add_snapshot(snapshot(H, 2)).unwrap();
    for at in [1000, H, 3_700_000, 3_900_000] {
        c.record(change(at, 5, 1)).unwrap();
    }
    assert_eq!(
        c.rebuild_plan(1, 3_800_000),
        Some((snapshot(H, 2), vec![change(3_700_000, 5, 1)]))
    );
    assert_eq!(c.rebuild_plan(1, 500), Some((snapshot(0, 1), vec![])));
    assert_eq!(c.rebuild_plan(2, 500), None);
    c.add_snapshot(snapshot(u64::MAX, 9)).unwrap();
    c.record(change(u64::MAX, -1, 0)).unwrap();
    assert_eq!(
        c.rebuild_plan(1, u64::MAX),
        Some((snapshot(u64::MAX, 9), vec![]))
    );
}
#[test]
fn retention_keeps_anchor() {
    let mut c = Chronicle::default();
    for hour in [0, 1, 23, 25] {
        c.add_snapshot(snapshot(hour * H, hour)).unwrap();
    }
    let cutoff = 86_400_000;
    for time in [1, cutoff - 1, cutoff, 25 * H] {
        c.record(change(time, 1, 2)).unwrap();
    }
    c.prune(2_678_400_000, DEFAULT_RETENTION_MS);
    assert_eq!(c.query(1, 0, cutoff), [change(cutoff, 1, 2)]);
    assert_eq!(c.rebuild_plan(1, 23 * H - 1), None);
    assert_eq!(
        c.rebuild_plan(1, cutoff),
        Some((snapshot(23 * H, 23), vec![change(cutoff, 1, 2)]))
    );
    assert_eq!(
        c.rebuild_plan(1, 90_000_000),
        Some((snapshot(25 * H, 25), vec![]))
    );
}
#[test]
fn cap_applies_before_or_after_snapshot_import() {
    for snapshots_first in [true, false] {
        let mut c = Chronicle::new(3);
        let snapshots = |c: &mut Chronicle| {
            for n in 0..=4 {
                c.add_snapshot(snapshot(n * M, n)).unwrap();
            }
        };
        if snapshots_first {
            snapshots(&mut c);
        }
        for i in 1..=5 {
            c.record(change(i * M, i as i32, 1)).unwrap();
        }
        if !snapshots_first {
            snapshots(&mut c);
        }
        assert_eq!(c.len(1), 3);
        assert_eq!(
            c.query(1, 0, u64::MAX),
            [
                change(3 * M, 3, 1),
                change(4 * M, 4, 1),
                change(5 * M, 5, 1)
            ]
        );
        assert_eq!(c.rebuild_plan(1, 3 * M - 1), None);
        assert_eq!(c.rebuild_plan(1, 3 * M), Some((snapshot(3 * M, 3), vec![])));
        assert_eq!(
            c.rebuild_plan(1, 5 * M),
            Some((snapshot(4 * M, 4), vec![change(5 * M, 5, 1)]))
        );
    }
}
#[test]
fn per_base_capacity_and_clock() {
    let mut c = Chronicle::new(1);
    c.record(change(200, 1, 2)).unwrap();
    let b = Change {
        base: 2,
        ..change(99, 3, 4)
    };
    c.record(b).unwrap();
    c.record(change(300, 2, 3)).unwrap();
    assert_eq!(c.query(1, 0, 999), [change(300, 2, 3)]);
    assert_eq!(c.query(2, 0, 999), [b]);
}
#[test]
fn backwards_rejected_even_after_pruning() {
    for max in [0, 1, 100] {
        let mut c = Chronicle::new(max);
        c.record(change(100, 1, 2)).unwrap();
        c.add_snapshot(snapshot(100, 1)).unwrap();
        assert_eq!(c.record(change(99, 2, 2)), Err(ChronError::TimeWentBack));
        assert_eq!(
            c.add_snapshot(snapshot(99, 2)),
            Err(ChronError::TimeWentBack)
        );
        c.prune(200, 0);
        let mut saved = Chronicle::decode(&c.encode()).unwrap();
        assert_eq!(
            saved.record(change(99, 1, 3)),
            Err(ChronError::TimeWentBack)
        );
        assert_eq!(saved.len(1), 0);
        assert_eq!(saved.encode(), c.encode());
    }
}
#[test]
fn codec_and_corruption() {
    let mut c = Chronicle::new(3);
    assert_eq!(&c.encode()[17..], &0xec1d4a5f9e5ea9ef_u64.to_le_bytes());
    for base in [0, 1, u32::MAX] {
        c.add_snapshot(Snapshot {
            base,
            ..snapshot(0, 1)
        })
        .unwrap();
        for x in [i32::MIN, i32::MAX, i32::MIN] {
            c.record(Change {
                base,
                ..change(200, x, u32::MAX)
            })
            .unwrap();
        }
    }
    let bytes = c.encode();
    let mut saved = Chronicle::decode(&bytes).unwrap();
    for base in [0, 1, u32::MAX] {
        assert_eq!(c.query(base, 0, 300), saved.query(base, 0, 300));
        assert_eq!(c.rebuild_plan(base, 300), saved.rebuild_plan(base, 300));
    }
    for state in [&mut c, &mut saved] {
        state.record(change(200, i32::MAX, 0)).unwrap();
    }
    assert_eq!(c.encode(), saved.encode());
    for i in 0..bytes.len() {
        assert!(Chronicle::decode(&bytes[..i]).is_err());
        let mut bad = bytes.clone();
        bad[i] ^= 1;
        assert_eq!(
            Chronicle::decode(&bad).unwrap_err(),
            if i == 0 {
                ChronError::Version
            } else {
                ChronError::Corrupt
            }
        );
    }
}

#[test]
fn positions_at_the_ends_of_the_coordinate_range_survive_encoding() {
    let mut c = Chronicle::default();
    let mut far = change(10_000, 0, 7);
    far.x = mw_coord::Coord::MAX;
    far.z = mw_coord::Coord::MIN;
    c.record(far).unwrap();
    let back = Chronicle::decode(&c.encode()).unwrap();
    assert_eq!(back.query(1, 0, 100_000), [far]);
}
