use mw_save::Persist;
use mw_survey::*;

fn sample(players: [u64; 2]) -> (SurveySave, TileSave) {
    let mut state = SurveySave::default();
    let mut tiles = TileSave::default();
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
        let book = state.books.entry(player).or_default();
        let id = book
            .add("西站", [1, 255, 2], [i64::MIN, 0, i64::MAX])
            .unwrap();
        book.set_team(id, true).unwrap();
        book.set_beam(id, false).unwrap();
        let gone = book.add("矿洞", [0; 3], [0; 3]).unwrap();
        book.remove(gone).unwrap();
        book.record_death([-30, 50, -10]);
        state
            .seen
            .entry(player)
            .or_default()
            .mark_around([-1, 2], 1);
        for chunk in [[0, 1], [-2, 2]] {
            let mut tile = Tile {
                chunk,
                heights: [-100; 256],
                colors: [65535; 256],
            };
            tile.heights[200] = 8000;
            tile.colors[200] = player as u16;
            tiles.tiles.insert((player, chunk), tile);
        }
    }
    state.books.insert(9, Book::default());
    state.seen.insert(7, Seen::default());
    state.layers.insert(6, Layer::default());
    (state, tiles)
}

#[test]
fn sorted_domains_and_roundtrip() {
    let (state, tiles) = sample([2, 1]);
    let (reverse, reverse_tiles) = sample([1, 2]);
    assert_eq!(state.domain(), "survey");
    assert_eq!(tiles.domain(), "survey-tiles");
    let b = state.save_state();
    let t = tiles.save_state();
    assert_eq!(b[0], 1);
    assert_eq!(t[0], 1);
    assert_eq!(t.len(), 5 + 2 * 12 + 4 * 1032);
    assert_eq!(b, reverse.save_state());
    assert_eq!(t, reverse_tiles.save_state());
    let mut round = SurveySave::default();
    let mut rt = TileSave::default();
    round.load_state(&b).unwrap();
    rt.load_state(&t).unwrap();
    assert_eq!(round, state);
    assert_eq!(rt, tiles);
    assert_eq!(
        round.books.get_mut(&1).unwrap().add("新站", [0; 3], [0; 3]),
        Ok(3)
    );
}

#[test]
fn scroll_is_atomic_and_preserves_reading_time() {
    let (state, _) = sample([2, 1]);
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
fn invalid_and_truncated_domains_leave_state_unchanged() {
    let (mut state, mut tiles) = sample([2, 1]);
    let (old, original) = (state.clone(), tiles.clone());
    let mut seed = 19u64;
    for n in 0..512 {
        let mut b = vec![1];
        for _ in 0..n {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
            b.push((seed >> 32) as u8);
        }
        assert!(state.load_state(&b).is_err());
        assert!(tiles.load_state(&b).is_err());
        let _ = Layer::default().read_scroll(&b);
    }
    for domain in [&mut state as &mut dyn Persist, &mut tiles] {
        let mut bytes = domain.save_state();
        for end in 0..bytes.len() {
            assert!(domain.load_state(&bytes[..end]).is_err());
        }
        bytes.push(0);
        assert!(domain.load_state(&bytes).is_err());
        bytes.pop();
        bytes[0] = 0;
        assert!(domain.load_state(&bytes).is_err());
    }
    assert_eq!(state, old);
    assert_eq!(tiles, original);
}
