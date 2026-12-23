//! 炸开之后、光照算完之前的估值：和算完的结果比，坑里不该是黑的。

use mw_world::*;
use std::collections::BTreeMap;

const STONE: BlockId = BlockId(1);

fn light_all(w: &mut World, reg: &Registry) {
    loop {
        let mut waiting = w.take_light_dirty();
        if waiting.is_empty() {
            return;
        }
        waiting.sort_unstable_by_key(|p| std::cmp::Reverse(p.y));
        for pos in waiting {
            let region = compute_region(w, reg, pos);
            apply_region(w, pos, region);
        }
    }
}

#[test]
fn a_fresh_crater_is_estimated_close_to_its_final_light() {
    let mut reg = Registry::new();
    reg.register(BlockDef::solid("base:stone", 1)).unwrap();
    let mut w = World::new();
    for x in -2..=2 {
        for z in -2..=2 {
            for y in 0..4 {
                let id = if y < 2 { STONE } else { AIR };
                w.insert_chunk(ChunkPos::new(x, y, z), Chunk::filled(id));
            }
        }
    }
    light_all(&mut w, &reg);
    // 地面以下的一个球，顶上开一个比它小的口：口子周围是悬着的顶。
    let mut edits: BTreeMap<ChunkPos, Vec<(LocalPos, BlockId)>> = BTreeMap::new();
    let mut holes = Vec::new();
    for x in -9..=9 {
        for y in 13..32 {
            for z in -9..=9 {
                let ball = x * x + (y - 22) * (y - 22) + z * z <= 81;
                let mouth = x * x + z * z <= 25 && y >= 22;
                if ball && y < 28 || mouth {
                    let p = BlockPos::new(x, y, z);
                    holes.push(p);
                    edits.entry(p.chunk()).or_default().push((p.local(), AIR));
                }
            }
        }
    }
    for (&chunk, cells) in &edits {
        w.edit_chunk(chunk, cells, &reg);
    }
    let stale: Vec<ChunkPos> = edits.keys().copied().collect();
    let estimate = |open: bool| {
        let mut seen = BTreeMap::new();
        for &pos in &stale {
            let mut parts = w.share_around(pos, 1);
            parts.iter_mut().for_each(|p| {
                if stale.contains(&p.pos) {
                    p.lit = None;
                }
            });
            estimate_sky(&mut parts, &[], &reg);
            if open {
                estimate_open(&mut parts, &stale, &reg);
            }
            let snapshot = World::from_shared(parts);
            for &h in holes.iter().filter(|h| h.chunk() == pos) {
                seen.insert((h.x, h.y, h.z), snapshot.light(h).sky);
            }
        }
        seen
    };
    let (before, after) = (estimate(false), estimate(true));
    light_all(&mut w, &reg);
    let dark = |seen: &BTreeMap<(Coord, Coord, Coord), u8>| {
        let short = |h: &&BlockPos| {
            let real = w.light(**h).sky;
            let got = seen[&(h.x, h.y, h.z)];
            assert!(got <= real, "{h:?} 估得比算完还亮 {got} {real}");
            real - got > 2
        };
        holes.iter().filter(short).count() as f64 / holes.len() as f64
    };
    let (before, after) = (dark(&before), dark(&after));
    println!("偏暗的格子 {before:.3} -> {after:.3}，共 {}", holes.len());
    assert!(before > 0.2, "{before}");
    assert!(after < 0.02, "{after}");
}
