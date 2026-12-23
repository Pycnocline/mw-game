//! 爆炸这类跨区块的成批改动：画面整批换上，换上之前保留旧画面，不露缺网格的区块。
mod common;
use common::{settle, streamer, Shown};
use mw_coord::Coord;
use mw_world::{BlockPos, ChunkPos, LocalPos, Registry, AIR};
use mw_worldgen::Palette;
use std::collections::{BTreeMap, HashSet};
use std::time::{Duration, Instant};

const START: BlockPos = BlockPos::new(8, 70, 8);

#[test]
fn a_crater_across_chunks_appears_in_one_frame() {
    let mut reg = Registry::new();
    Palette::register(&mut reg).unwrap();
    for threads in [1, 3] {
        let mut s = streamer(9, threads, 3, 3);
        let mut shown = Shown::default();
        settle(&mut s, START, &mut shown);
        // 从地表往下挖一个跨八个以上区块的坑，坑底原来是整个埋着、没有网格的区块。
        let mut edits: BTreeMap<ChunkPos, Vec<(LocalPos, mw_world::BlockId)>> = BTreeMap::new();
        for x in -10..26 {
            for y in 20..90 {
                for z in -10..26 {
                    let p = BlockPos::new(x, y, z);
                    edits.entry(p.chunk()).or_default().push((p.local(), AIR));
                }
            }
        }
        // 原本就全是空气的区块没有改动，不算在内。
        edits.retain(|&chunk, cells| s.world_mut().edit_chunk(chunk, cells, &reg) > 0);
        s.swap_together();
        let touched: HashSet<[Coord; 3]> = edits.keys().map(|c| [c.x, c.y, c.z]).collect();
        let before: HashSet<[Coord; 3]> = shown.meshes.keys().copied().collect();
        let start = Instant::now();
        let first = loop {
            let u = s.update(START);
            let changed: HashSet<[Coord; 3]> = u
                .meshes
                .iter()
                .map(|m| {
                    m.key
                        .map(|v| Coord::try_from(v).expect("区块键超出坐标范围"))
                })
                .chain(u.removed.iter().copied())
                .filter(|k| touched.contains(k))
                .collect();
            shown.apply(u);
            if !changed.is_empty() {
                break changed;
            }
            assert!(start.elapsed() < Duration::from_secs(60), "一直没换上");
            std::thread::sleep(Duration::from_millis(1));
        };
        assert!(!s.swap_pending(), "一帧里换完整批");
        settle(&mut s, START, &mut shown);
        // 最终有网格或被撤下的改动区块，第一次换上那一帧就已经都到了。
        let ended: Vec<_> = touched
            .iter()
            .filter(|k| before.contains(*k) || shown.meshes.contains_key(*k))
            .filter(|k| !first.contains(*k))
            .collect();
        assert!(
            ended.is_empty(),
            "threads={threads} 落在后面的区块 {ended:?}"
        );
    }
}

#[test]
fn edits_that_never_stop_still_reach_the_screen() {
    let mut reg = Registry::new();
    Palette::register(&mut reg).unwrap();
    let mut s = streamer(9, 2, 3, 3);
    let mut shown = Shown::default();
    settle(&mut s, START, &mut shown);
    // 像连锁爆炸那样每次更新都再挖一点，画面不能一直扣着不换。
    let (mut swaps, mut waited) = (0, 0);
    for i in 0..600 {
        let p = BlockPos::new(-20 + i % 40, 66 - i / 40, i % 7);
        s.world_mut().set_block_with(p, AIR, &reg);
        s.swap_together();
        let u = s.update(START);
        waited = if u.meshes.is_empty() && u.removed.is_empty() {
            waited + 1
        } else {
            swaps += 1;
            0
        };
        shown.apply(u);
        assert!(waited < 90, "第 {i} 次还没换上");
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(swaps > 5, "{swaps}");
    settle(&mut s, START, &mut shown);
    assert!(!s.swap_pending());
}
