//! 批量加载光照的耗时参考，手动运行：`cargo test --release -p mw-world --test bench_light -- --ignored --nocapture`。
use mw_world::*;
use std::time::Instant;
/// 起伏的地表区块。
fn terrain(x: i32, z: i32) -> Chunk {
    let mut c = Chunk::default();
    for lx in 0..16u8 {
        for lz in 0..16u8 {
            let h = (lx as u32 * 7 + lz as u32 * 3 + (x * 3 + z * 5).unsigned_abs()) % 6;
            for ly in 0..h as u8 {
                c.set(LocalPos::new(lx, ly, lz), BlockId(1));
            }
        }
    }
    c
}

#[test]
#[ignore]
fn bench_batch_load() {
    let mut r = Registry::new();
    r.register(BlockDef::solid("base:stone", 1)).unwrap();
    let mut w = World::new();
    for z in -4i32..=4 {
        for x in -4i32..=4 {
            for y in -2..=1 {
                let c = match y {
                    ..=-1 => Chunk::filled(BlockId(1)),
                    0 => terrain(x, z),
                    _ => Chunk::default(),
                };
                w.insert_chunk(ChunkPos::new(coord(x), y, coord(z)), c);
            }
        }
    }
    let t = Instant::now();
    let n = FloodLight.update(&mut w, &r);
    eprintln!(
        "BENCH chunks={} changed={} ms={}",
        w.loaded_count(),
        n,
        t.elapsed().as_millis()
    );
    let t = Instant::now();
    w.set_block(BlockPos::new(3, 5, 3), BlockId(1));
    FloodLight.update(&mut w, &r);
    eprintln!("BENCH single edit ms={}", t.elapsed().as_millis());
}
