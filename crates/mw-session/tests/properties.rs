use mw_session::*;
use std::collections::HashMap;

fn draw(state: &mut u64) -> u64 {
    *state ^= *state << 13;
    *state ^= *state >> 7;
    *state ^= *state << 17;
    *state
}

#[test]
fn interleaved_receipts_survive_restarts() {
    let mut t = OpTable::new(32);
    let mut restored = OpTable::new(32);
    let mut committed = HashMap::new();
    let mut seed = 1234567;
    for tick in 0u64..10000 {
        let p = PlayerId(draw(&mut seed) % 5);
        let id = OpId(tick / 20 + draw(&mut seed) % 70 + 1);
        let d = Digest(draw(&mut seed) % 3);
        if tick % 73 == 0 {
            let saved = t.to_bytes();
            restored = OpTable::from_bytes(&saved, 32).unwrap();
            assert_eq!(restored.to_bytes(), saved);
        }
        let a = t.admit(p, id, d);
        assert_eq!(a, restored.admit(p, id, d));
        match a {
            Admit::New => {
                assert!(!committed.contains_key(&(p, id)));
                if draw(&mut seed) % 10 == 0 {
                    t.abort(p, id);
                    restored.abort(p, id);
                } else {
                    let b = tick.to_le_bytes().to_vec();
                    assert!(committed.insert((p, id), (d, b.clone())).is_none());
                    t.commit(p, id, b.clone()).unwrap();
                    restored.commit(p, id, b).unwrap();
                }
            }
            Admit::Replay(bytes) => {
                let (prior, result) = &committed[&(p, id)];
                assert_eq!(*prior, d);
                assert_eq!(result, &bytes.to_bytes());
            }
            Admit::Conflict => assert_ne!(committed[&(p, id)].0, d),
            Admit::Stale { floor } => assert!(id < floor),
            other => panic!("{other:?}"),
        }
    }
    assert!(committed.len() > 1000);
}

#[test]
fn hostile_input_and_monotone_view() {
    let mut t = OpTable::default();
    for n in 1..5 {
        t.admit(PlayerId(1), OpId(n), Digest(0));
        t.commit(PlayerId(1), OpId(n), vec![1, 2, 3]).unwrap();
    }
    let bytes = t.to_bytes();
    let invalid = |b: &[u8]| {
        assert!(matches!(
            OpTable::from_bytes(b, 5),
            Err(SessionError::BadBytes(_))
        ))
    };
    for i in 0..bytes.len() {
        invalid(&bytes[..i]);
    }
    for offset in [1, 25, 49] {
        let mut b = bytes.clone();
        b[offset..offset + 8].fill(255);
        invalid(&b);
    }
    let mut wrong = bytes.clone();
    wrong[0] = 2;
    invalid(&wrong);
    wrong = bytes.clone();
    wrong.push(0);
    invalid(&wrong);
    wrong = bytes.clone();
    wrong[60] = 1;
    invalid(&wrong);
    let mut seed = 9867u64;
    let mut view = WorldView::default();
    for i in 0..5000 {
        let mut b = bytes.clone();
        let pos = draw(&mut seed) as usize % b.len();
        b[pos] = draw(&mut seed) as u8;
        if let Ok(t) = OpTable::from_bytes(&b, 128) {
            assert_eq!(t.to_bytes(), b)
        }
        let before = view.applied;
        let v = i + draw(&mut seed) % 30;
        if draw(&mut seed) % 3 == 0 {
            view.on_snapshot(v);
        } else {
            view.on_delta(v.saturating_sub(1), v);
        }
        assert!(view.applied >= before);
    }
}
