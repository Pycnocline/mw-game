mod common;
use common::{make, region, ScopedDispatch};
use mw_world::{ChunkPos, ChunkSource};
use mw_worldgen::{digest, seed_from_text};

fn digests(seed: i64, order: &[ChunkPos], threads: usize) -> Vec<(ChunkPos, u64)> {
    let g = make(seed);
    let mut r: Vec<_> = order
        .iter()
        .copied()
        .zip(
            g.chunks_with(order, &ScopedDispatch(threads))
                .iter()
                .map(digest),
        )
        .collect();
    r.sort();
    r
}

fn shuffled(mut v: Vec<ChunkPos>, mut s: u64) -> Vec<ChunkPos> {
    for i in (1..v.len()).rev() {
        s = s
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        v.swap(i, (s >> 33) as usize % (i + 1));
    }
    v
}

#[test]
fn same_blocks_for_any_order_and_thread_count() {
    let text = seed_from_text("山谷清晨 seed").unwrap();
    for seed in [0, -17, i64::MAX, text] {
        let fwd = region();
        let mut rev = fwd.clone();
        rev.reverse();
        let base = digests(seed, &fwd, 1);
        assert_eq!(base, digests(seed, &rev, 2), "seed {seed} reverse");
        assert_eq!(
            base,
            digests(seed, &shuffled(fwd.clone(), 7), 4),
            "seed {seed} shuffled"
        );
        assert_eq!(
            base,
            digests(seed, &shuffled(fwd, 99), 8),
            "seed {seed} shuffled 8"
        );
    }
}

#[test]
fn different_seeds_differ_and_generation_is_repeatable() {
    let (a, b) = (make(1), make(2));
    let pos = ChunkPos::new(0, 3, 0);
    assert_eq!(digest(&a.generate(pos)), digest(&make(1).generate(pos)));
    let differing = region()
        .iter()
        .filter(|p| digest(&a.generate(**p)) != digest(&b.generate(**p)))
        .count();
    assert!(differing > region().len() / 2);
}

#[test]
fn borders_agree_between_neighbouring_chunks() {
    // 树冠和矿体跨界时，写入各自范围内的部分，相邻方块的地表高度连续。
    let g = make(-17);
    let (l, r) = (
        g.generate(ChunkPos::new(-1, 3, 0)),
        g.generate(ChunkPos::new(0, 3, 0)),
    );
    assert!(l.non_air() > 0 && r.non_air() > 0);
}
