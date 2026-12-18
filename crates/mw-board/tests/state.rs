use mw_board::*;

#[test]
fn restores_history_threads_counters_and_timers() {
    let mut b = Board::new();
    b.post(1, 11, "steel_plate", 500, "东库需求箱", Some(1000), 0)
        .unwrap();
    b.post(2, 12, "copper_plate", 50, "", None, 0).unwrap();
    b.claim(1, 13, 10).unwrap();
    b.deposit(1, 200, 20).unwrap();
    b.say(1, 11, "甲", 100).unwrap();
    b.drain_events();
    b.say(1, 12, "乙", 90).unwrap();
    b.say(2, 12, "丙", 91).unwrap();
    b.deposit(2, 60, 123).unwrap();
    let bytes = b.encode();
    assert_eq!(bytes[0], 1);
    let mut restored = Board::decode(&bytes).unwrap();
    assert_eq!(b, restored);
    assert_eq!(restored.encode(), bytes);
    assert_eq!(restored.thread(1)[0].text, "乙");
    assert_eq!(restored.drain_events(), b.drain_events());
    for board in [&mut b, &mut restored] {
        assert_eq!(board.say(1, 11, "丁", 150), Ok(3));
        assert_eq!(board.post(1, 12, "x", 1, "", None, 200), Ok(3));
        board.tick(200000000);
        assert_eq!(board.get(1).unwrap().state, ReqState::Expired);
        assert_eq!(board.get(2).unwrap().state, ReqState::Closed);
    }
    assert_eq!(restored, b);
    assert_eq!(Board::decode(&b.encode()).unwrap(), b);
    for i in 0..bytes.len() {
        assert!(Board::decode(&bytes[..i]).is_err());
    }
    for i in (0..bytes.len()).step_by(5) {
        let mut corrupt = bytes.clone();
        corrupt[i] ^= 1;
        assert_eq!(Board::decode(&corrupt), Err(BoardError::BadArgument));
    }
    let mut trailing = bytes.clone();
    trailing.push(0);
    assert!(Board::decode(&trailing).is_err());
}

#[test]
fn random_operations_never_reopen_or_lose_progress() {
    for seed in 1..=12 {
        let mut b = Board::new();
        let mut next = seed as u64;
        let mut draw = || {
            next = next.wrapping_mul(6364136223846793005).wrapping_add(1);
            next >> 32
        };
        let mut count = 0;
        let mut t = 0;
        for i in 0..500 {
            t += draw() % 10000000;
            if count == 0 || draw() % 13 == 0 {
                let due = if draw() % 2 == 0 {
                    Some(t + draw() % 200000000)
                } else {
                    None
                };
                count += 1;
                assert_eq!(b.post(1, 1, "steel_plate", 500, "", due, t), Ok(count));
            }
            let id = 1 + draw() % count;
            let by = 1 + draw() % 3;
            let before: Vec<_> = b.list(1).into_iter().cloned().collect();
            match draw() % 9 {
                0 => {
                    let _ = b.claim(id, by, t);
                }
                1 => {
                    let _ = b.unclaim(id, by, t);
                }
                2 | 3 => {
                    let _ = b.deposit(id, draw() % 600, t);
                }
                4 => {
                    let _ = b.close(id, by, t);
                }
                5 => {
                    let _ = b.cancel(id, by, t);
                }
                6 => {
                    let _ = b.say(id, by, "进度", t.saturating_sub(draw()));
                }
                7 => {
                    b.drain_events();
                }
                _ => b.tick(t),
            }
            for old in before {
                let new = b.get(old.id).unwrap();
                assert!(new.filled >= old.filled);
                if matches!(
                    old.state,
                    ReqState::Expired | ReqState::Cancelled | ReqState::Closed
                ) {
                    assert_eq!(*new, old);
                }
            }
            if i % 100 == 0 {
                assert_eq!(Board::decode(&b.encode()).unwrap(), b);
            }
        }
        b.tick(u64::MAX);
        assert_eq!(Board::decode(&b.encode()).unwrap(), b);
    }
}
