use mw_world::{ChunkPos, Registry};
use mw_worldgen::{Palette, WorldGen};
use std::time::Instant;

fn main() {
    let mut reg = Registry::new();
    let g = WorldGen::standard(1, Palette::register(&mut reg).unwrap());
    // 8 个区块半径的圆盘，地表附近 y 0..=7 共 8 层（0..128），再加高层。
    let mut list = Vec::new();
    for cy in 0..=9 {
        for cz in -8..=8 {
            for cx in -8..=8 {
                if cx * cx + cz * cz <= 64 {
                    list.push(ChunkPos::new(cx, cy, cz));
                }
            }
        }
    }
    for threads in [1, 4] {
        let t = Instant::now();
        let out = g.chunks(&list, threads);
        let d = t.elapsed();
        println!(
            "threads {threads}: {} chunks in {:.2?}, {:.2} ms/chunk ({} nonair)",
            list.len(),
            d,
            d.as_secs_f64() * 1000.0 / list.len() as f64,
            out.iter().map(|c| c.non_air()).sum::<usize>()
        );
    }
    spawn_timing(&g);
    let mut each: Vec<f64> = list
        .iter()
        .map(|p| {
            let t = Instant::now();
            std::hint::black_box(g.chunk(*p));
            t.elapsed().as_secs_f64() * 1000.0
        })
        .collect();
    each.sort_by(|a, b| a.total_cmp(b));
    let q = |f: f64| each[((each.len() - 1) as f64 * f) as usize];
    println!(
        "per chunk ms: p50 {:.3} p95 {:.3} p99 {:.3} max {:.3}",
        q(0.5),
        q(0.95),
        q(0.99),
        q(1.0)
    );
}

#[allow(dead_code)]
fn spawn_timing(g: &WorldGen) {
    let t = Instant::now();
    let r = mw_worldgen::find_spawn(g, &mw_worldgen::SpawnPreset::default());
    println!(
        "spawn search: {:?} in {:.2?}",
        r.map(|s| s.index),
        t.elapsed()
    );
}
