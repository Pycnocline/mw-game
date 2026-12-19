use mw_save::{Persist, Writer};
use mw_survey::*;

fn sample(players: [u64; 2]) -> SurveySave {
    let mut state = SurveySave::default();
    for player in players {
        let layer = state.layers.entry(player).or_default();
        let deposit = SiteKey {
            kind: SiteKind::Deposit,
            pos: [-12, player as i64, 30],
        };
        layer.record(
            deposit,
            Entry {
                level: 3,
                reading: Some(Reading {
                    remaining: 321,
                    at_ms: 2000,
                }),
            },
        );
        layer.discover(SiteKey {
            kind: SiteKind::FluidField,
            pos: [-1, 0, 2],
        });
        layer.discover(SiteKey {
            kind: SiteKind::Ruin,
            pos: [1, 70, 1],
        });
        state
            .seen
            .entry(player)
            .or_default()
            .mark_around([-1, 2], 1);
    }
    state.seen.insert(7, Seen::default());
    state.layers.insert(6, Layer::default());
    state
}

#[test]
fn sorted_domain_and_roundtrip() {
    let state = sample([2, 1]);
    let reverse = sample([1, 2]);
    assert_eq!(state.domain(), "survey");
    let b = state.save_state();
    assert_eq!(b[0], 1);
    assert_eq!(b, reverse.save_state());
    let mut round = SurveySave::default();
    round.load_state(&b).unwrap();
    assert_eq!(round, state);
}

#[test]
fn seen_mark_around_tracks_expected_chunks() {
    let mut seen = Seen::default();
    seen.mark_around([0, 0], 1);
    assert_eq!(seen.len(), 9);
    assert!(!seen.contains([2, 0]));
    assert!(seen.contains([-1, 1]));
}

#[test]
fn legacy_book_flag_is_rejected_atomically() {
    let original = sample([1, 2]);
    let mut state = original.clone();
    let mut w = Writer::new();
    w.u8(1).u32(1).u64(1).u8(2);
    let err = state.load_state(&w.finish()).unwrap_err();
    assert_eq!(err, "勘探域不包含个人路标，请由地图维护");
    assert_eq!(state, original);
}

#[test]
fn scroll_is_atomic_and_preserves_reading_time() {
    let state = sample([2, 1]);
    let mut target = state.layers[&2].clone();
    let source = &state.layers[&1];
    let bytes = source.to_scroll(3000);
    let mut expected = target.clone();
    expected.merge(source);
    let mut bad = bytes.clone();
    bad.push(0);
    assert!(target.read_scroll(&bad).is_err());
    for end in 0..bytes.len() {
        assert!(target.read_scroll(&bytes[..end]).is_err());
        assert_eq!(target, state.layers[&2]);
    }
    target.read_scroll(&bytes).unwrap();
    target.read_scroll(&bytes).unwrap();
    assert_eq!(target, expected);
    assert_eq!(target.to_scroll(5000), expected.to_scroll(5000));
}

#[test]
fn invalid_and_truncated_domain_leaves_state_unchanged() {
    let mut state = sample([2, 1]);
    let old = state.clone();
    let mut seed = 19u64;
    for n in 0..512 {
        let mut b = vec![1];
        for _ in 0..n {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
            b.push((seed >> 32) as u8);
        }
        assert!(state.load_state(&b).is_err());
        let _ = Layer::default().read_scroll(&b);
    }
    let mut bytes = state.save_state();
    for end in 0..bytes.len() {
        assert!(state.load_state(&bytes[..end]).is_err());
    }
    bytes.push(0);
    assert!(state.load_state(&bytes).is_err());
    bytes.pop();
    bytes[0] = 0;
    assert!(state.load_state(&bytes).is_err());
    assert_eq!(state, old);
}
