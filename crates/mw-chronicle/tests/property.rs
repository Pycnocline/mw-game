use mw_chronicle::*;
use mw_coord::coord;

#[test]
fn random_histories_match_retained_reference() {
    // 使用独立的顺序列表模型检查每一步合并和重建边界。
    let mut state = 75u64;
    let mut next = || {
        state = state
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        state >> 32
    };
    for cap in [1, 17, 400] {
        let mut c = Chronicle::new(cap);
        let mut retained = Vec::<Change>::new();
        let mut snapshots = Vec::<Snapshot>::new();
        let mut now = 0;
        for i in 0..2000 {
            if i % 20 == 0 {
                let s = Snapshot {
                    at_ms: now,
                    base: 8,
                    id: i,
                };
                snapshots.push(s);
                c.add_snapshot(s).unwrap();
            }
            now += next() % 5000;
            let change = Change {
                at_ms: now,
                base: 8,
                x: coord((next() % 7) as i32),
                y: 0,
                z: 0,
                block: (next() % 9) as u32,
            };
            retained.retain(|v| v.x != change.x || v.at_ms / 60_000 != now / 60_000);
            retained.push(change);
            if retained.len() > cap {
                retained.remove(0);
                let anchor = retained[0].at_ms;
                while snapshots.len() > 1 && snapshots[1].at_ms <= anchor {
                    snapshots.remove(0);
                }
            }
            c.record(change).unwrap();
            if i % 100 == 0 {
                c = Chronicle::decode(&c.encode()).unwrap();
            }
            assert_eq!(c.query(8, 0, now), retained);
            for t in [now, next() % (now + 1)] {
                let reference = snapshots.iter().rev().find(|s| s.at_ms <= t).map(|&s| {
                    let changes = retained
                        .iter()
                        .filter(|v| v.at_ms > s.at_ms && v.at_ms <= t)
                        .copied()
                        .collect();
                    (s, changes)
                });
                assert_eq!(c.rebuild_plan(8, t), reference);
            }
        }
    }
}
