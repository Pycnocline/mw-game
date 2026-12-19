mod common;
use common::*;
use mw_wire::*;
use mw_world::{BlockId, Chunk, ChunkPos, LocalPos};

fn full(rev: u64) -> ChunkFull {
    ChunkFull {
        pos: P,
        rev,
        chunk: Chunk::default(),
    }
}
fn delta(a: u64, b: u64) -> ChunkDelta {
    ChunkDelta {
        pos: P,
        base_rev: a,
        new_rev: b,
        runs: vec![Run {
            start: a as u16,
            len: 1,
            block: b as u32,
        }],
    }
}
#[test]
fn reordered_chain_and_duplicates() {
    let mut r = Receiver::default();
    assert_eq!(r.on_full(full(10)), Applied::Applied);
    assert_eq!(r.on_delta(delta(12, 13)), Applied::Buffered);
    assert!(r.take_ready().is_empty());
    assert_eq!(r.on_delta(delta(10, 12)), Applied::Applied);
    let mut ready = r.take_ready();
    assert_eq!(ready, [delta(10, 12), delta(12, 13)]);
    assert_eq!(r.on_delta(delta(10, 12)), Applied::Duplicate);
    assert_eq!(r.on_delta(delta(13, 14)), Applied::Applied);
    ready.extend(r.take_ready());
    let mut c = Chunk::default();
    let mut expected = c.clone();
    let map = ids();
    for d in ready {
        apply_delta(&mut c, &d, &map)
    }
    for (i, b) in [(10, 12), (12, 13), (13, 14)] {
        expected.set(LocalPos::from_index(i), BlockId(b));
    }
    assert!(c.iter().eq(expected.iter()));
    assert!(diff(&c, &expected, &wire).is_empty());
    assert_eq!(r.revision(P), Some(14));
}

#[test]
fn overflow_and_rebase() {
    let mut r = Receiver::new(2);
    r.on_full(full(10));
    for base in [20, 30] {
        assert_eq!(r.on_delta(delta(base, base + 1)), Applied::Buffered)
    }
    assert_eq!(r.on_delta(delta(40, 41)), Applied::NeedFull(P));
    assert!(r.finish_window().is_empty());
    r.on_full(full(45));
    assert_eq!(r.on_delta(delta(45, 46)), Applied::Applied);
    assert_eq!(r.on_delta(delta(50, 51)), Applied::Buffered);
    r.on_delta(delta(50, 52));
    assert_eq!(r.on_full(full(50)), Applied::Applied);
    assert_eq!(r.take_ready(), [delta(50, 52)]);
    assert_eq!(r.revision(P), Some(52));
    assert_eq!(r.on_full(full(52)), Applied::Duplicate);
    let other = ChunkPos::new(-1, 1, 99);
    let mut d = delta(11, 15);
    d.pos = other;
    r.on_delta(d);
    assert_eq!(r.finish_window(), [other]);
}

#[test]
fn shuffled_with_lost_predecessor() {
    let mut seed = 123456_u64;
    for trial in 0..128 {
        let mut r = Receiver::new(32);
        r.on_full(full(1));
        let mut input: Vec<_> = (1..30).flat_map(|n| [n, n]).collect();
        let mut at = 1;
        while !input.is_empty() {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
            let n = input.swap_remove(seed as usize % input.len());
            if trial % 2 == 1 && n == 10 {
                continue;
            }
            r.on_delta(delta(n, n + 1));
            for d in r.take_ready() {
                assert_eq!(at, d.base_rev);
                at = d.new_rev
            }
        }
        assert_eq!(r.revision(P), Some(at));
        if trial % 2 == 0 {
            assert_eq!(at, 30);
            assert!(r.finish_window().is_empty())
        } else {
            assert_eq!(at, 10);
            assert_eq!(r.finish_window(), [P])
        }
    }
}

#[test]
fn independent_entity_domains() {
    let mut r = EntityReceiver::new(1);
    let d = |a| EntityDelta {
        base_rev: a,
        new_rev: a + 1,
        ops: vec![],
    };
    assert_eq!(r.on_delta(d(5)), EntityApplied::Buffered);
    assert_eq!(r.on_full(5), EntityApplied::Applied);
    assert_eq!(r.take_ready(), [d(5)]);
    assert_eq!(r.on_delta(d(5)), EntityApplied::Duplicate);
    assert_eq!(r.on_delta(d(8)), EntityApplied::Buffered);
    assert_eq!(r.on_delta(d(10)), EntityApplied::NeedFull);
}

#[test]
fn forgetting_a_chunk_drops_its_chain_and_pending_deltas() {
    let mut r = Receiver::default();
    assert_eq!(r.on_full(full(10)), Applied::Applied);
    assert_eq!(r.on_delta(delta(10, 11)), Applied::Applied);
    assert_eq!(r.tracked_chunks(), 1);
    r.forget(P);
    assert_eq!(r.tracked_chunks(), 0);
    assert_eq!(r.revision(P), None);
    assert!(r.take_ready().is_empty());
    // 卸载后再收到旧增量，不能接在已被丢弃的链上。
    assert_ne!(r.on_delta(delta(11, 12)), Applied::Applied);
}
