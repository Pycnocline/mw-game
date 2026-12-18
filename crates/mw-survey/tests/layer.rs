use mw_survey::*;
use std::collections::BTreeSet;

fn entry(level: u8) -> Entry {
    Entry {
        level,
        reading: None,
    }
}
fn read(remaining: u32, at_ms: u64) -> Entry {
    Entry {
        level: 3,
        reading: Some(Reading { remaining, at_ms }),
    }
}
fn key(pos: [i64; 3]) -> SiteKey {
    SiteKey {
        kind: SiteKind::Deposit,
        pos,
    }
}

#[test]
fn merge_and_mining() {
    let d = key([10, 30, 10]);
    let e = key([30, 40, 50]);
    let mut a = Layer::default();
    a.record(d, read(1200, 1000000));
    a.discover(e);
    let mut b = Layer::default();
    b.record(d, read(900, 1500000));
    b.record(e, entry(2));
    let mut forward = a.clone();
    forward.merge(&b);
    b.merge(&a);
    assert_eq!(b, forward);
    forward.merge(&b);
    assert_eq!(b, forward);
    assert_eq!(b.get(&d), Some(&read(900, 1500000)));
    assert_eq!(b.get(&e), Some(&entry(2)));
    b.on_mined(d, 1600000);
    assert_eq!(b.get(&d), Some(&read(899, 1600000)));
    assert_eq!(
        merge_entry(&read(500, 2000000), &read(520, 2000000)),
        read(500, 2000000)
    );
}

#[test]
fn exhaustive_merge_laws() {
    let mut cases = vec![];
    for level in 0..=3 {
        for reading in [
            None,
            read(1200, 1000).reading,
            read(900, 1500).reading,
            read(500, 2000).reading,
            read(520, 2000).reading,
        ] {
            cases.push(Entry { level, reading });
        }
    }
    for a in &cases {
        // 等级不到 3 的无效读数先规范化，幂等比较的是可存储状态。
        let valid = if a.level == 3 { *a } else { entry(a.level) };
        assert_eq!(merge_entry(a, a), valid);
        for b in &cases {
            let ab = merge_entry(a, b);
            assert_eq!(ab, merge_entry(b, a));
            if ab.level < 3 {
                assert!(ab.reading.is_none());
            }
            for c in &cases {
                assert_eq!(merge_entry(&ab, c), merge_entry(a, &merge_entry(b, c)));
            }
        }
    }
}

fn info(pos: [i64; 3]) -> DepositInfo {
    DepositInfo {
        key: key(pos),
        main: "铁".into(),
        comps: vec![("铜".into(), 2), ("石英".into(), 1)],
        band: 2,
        remaining: 1500,
        root: pos,
    }
}

struct World {
    reverse: bool,
}
impl SurveyWorld for World {
    fn deposits_in(&self, x0: i64, z0: i64, x1: i64, z1: i64) -> Vec<DepositInfo> {
        let sites = [
            [30, 30, 30],
            [48, 20, 0],
            [49, 20, 0],
            [0, 20, 96],
            [0, 20, 160],
            [160, 0, 160],
        ];
        let mut result: Vec<_> = sites
            .into_iter()
            .filter(|p| (x0..=x1).contains(&p[0]) && (z0..=z1).contains(&p[2]))
            .map(info)
            .collect();
        if self.reverse {
            result.reverse();
        }
        result
    }
    fn fields_in(&self, _: i64, _: i64, _: i64, _: i64) -> Vec<FieldInfo> {
        vec![FieldInfo {
            key: SiteKey {
                kind: SiteKind::FluidField,
                pos: [2, 0, 0],
            },
            fluid: "水".into(),
            reserve_permille: 456,
        }]
    }
    fn field_position(&self, f: &FieldInfo) -> [i64; 3] {
        [f.key.pos[0] * 48, 0, 0]
    }
}

#[test]
fn horizontal_detector_bounds_and_order() {
    assert_eq!(DETECTOR_RANGE, [48, 96, 160]);
    let w = World { reverse: false };
    let at = [0, 64, 0];
    let sites = [
        [30, 30, 30],
        [48, 20, 0],
        [49, 20, 0],
        [0, 20, 96],
        [0, 20, 160],
    ];
    let mut expected = Layer::default();
    for (tier, n) in [(1, 2), (2, 4), (3, 5)] {
        let hits = scan(&w, tier, at, 1234);
        assert_eq!(
            hits,
            scan(&World { reverse: true }, tier, [0, i64::MAX, 0], 1234)
        );
        let deposits: BTreeSet<_> = hits
            .iter()
            .filter(|(k, _)| k.kind == SiteKind::Deposit)
            .map(|(k, _)| k.pos)
            .collect();
        assert_eq!(deposits, sites[..n].iter().copied().collect());
        assert_eq!(hits.len(), n + usize::from(tier >= 2));
        assert_eq!(expected.scan_into(&w, tier, at, 1234), hits.len());
        for (k, e) in hits {
            let remaining = if k.kind == SiteKind::Deposit {
                1500
            } else {
                456
            };
            assert_eq!(
                e,
                if tier < 3 {
                    entry(tier)
                } else {
                    read(remaining, 1234)
                }
            );
        }
    }
    for order in [[3, 2, 1], [2, 1, 3], [1, 3, 2]] {
        let mut result = Layer::default();
        for tier in order {
            let mut partial = Layer::default();
            partial.scan_into(&w, tier, at, 1234);
            result.merge(&partial);
        }
        assert_eq!(result, expected);
    }
    assert!(scan(&w, 0, at, 0).is_empty());
    assert!(scan(&w, 4, at, 0).is_empty());
}

#[test]
fn reveal_only_known_facts() {
    let d = info([10, 30, 10]);
    assert_eq!(deposit_view(&d, &entry(0)), None);
    let one = DepositView {
        main: Some("铁".into()),
        ..Default::default()
    };
    assert_eq!(deposit_view(&d, &entry(1)), Some(one.clone()));
    let two = DepositView {
        comps: Some(d.comps.clone()),
        band: Some(2),
        ..one
    };
    assert_eq!(deposit_view(&d, &entry(2)), Some(two.clone()));
    let snapshot = read(1500, 345);
    let three = DepositView {
        remaining: snapshot.reading,
        root: Some([10, 30, 10]),
        ..two
    };
    assert_eq!(
        deposit_view(
            &DepositInfo {
                remaining: 990,
                ..d
            },
            &snapshot
        ),
        Some(three)
    );
    let field = World { reverse: false }.fields_in(0, 0, 0, 0).remove(0);
    assert_eq!(
        field_view(&field, &entry(2)).unwrap().reserve_permille,
        None
    );
    assert_eq!(
        field_view(&field, &read(320, 5)).unwrap().reserve_permille,
        read(320, 5).reading
    );
}

#[test]
fn progress_and_extractor() {
    let mut l = Layer::default();
    let (a, b, c) = (key([-1; 3]), key([0; 3]), key([1; 3]));
    l.record(c, entry(2));
    l.on_mined(b, 0);
    assert_eq!(l.get(&b), Some(&entry(1)));
    l.record(a, read(1, 10));
    l.on_mined(a, 11);
    l.on_mined(a, 12);
    assert!(l.depleted(&a));
    assert!(!l.depleted(&c));
    assert_eq!(l.get(&a), Some(&read(0, 12)));
    l.record(
        SiteKey {
            kind: SiteKind::Ruin,
            pos: [2; 3],
        },
        entry(2),
    );
    assert_eq!(l.eligible_for_extractor(), [a, c]);
    assert_eq!(l.count_at_least(SiteKind::Deposit, 2), 2);
}
