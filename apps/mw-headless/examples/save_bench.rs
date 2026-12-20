//! 存档主线程阻塞基准：同步 flush 与后台交接各自的耗时分布（只留程序，不作验收门槛）。
//!
//! 用法：`cargo run --release -p mw-headless --example save_bench -- [区块数=512] [轮数=20]`
//! 输出主线程在 `put`+`flush` 上的阻塞 P50/P99 与 `barrier` 等落盘耗时；结果依赖磁盘与机器，需另测。

use mw_save::{ChunkStore, DirStore, StateStore, WorldMeta};
use mw_world::{BlockDef, BlockId, Chunk, ChunkPos, LocalPos, Registry};
use std::time::{Duration, Instant};

fn chunk(i: usize) -> Chunk {
    let mut c = Chunk::filled(BlockId(1));
    for k in 0..64 {
        c.set(LocalPos::from_index((i * 31 + k * 97) % 4096), BlockId(2));
    }
    c
}

fn pct(v: &mut [Duration], p: f64) -> Duration {
    v.sort();
    v[((v.len() as f64 - 1.0) * p).round() as usize]
}

fn run(background: bool, chunks: usize, rounds: usize) -> (Vec<Duration>, Vec<Duration>) {
    let dir = std::env::temp_dir().join(format!("mw-save-bench-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut reg = Registry::new();
    reg.register(BlockDef::solid("base:stone", 1)).unwrap();
    reg.register(BlockDef::solid("base:dirt", 2)).unwrap();
    let mut s = DirStore::create(&dir, &reg, WorldMeta::default()).unwrap();
    if background {
        s.enable_background().unwrap();
    }
    let (mut block, mut total) = (Vec::new(), Vec::new());
    for round in 0..rounds {
        let t = Instant::now();
        for i in 0..chunks {
            s.put(
                ChunkPos::new((i % 64) as i32, (i / 64) as i32, round as i32 % 4),
                &chunk(i + round),
            );
        }
        s.begin_batch();
        s.write_state("bench", &vec![round as u8; 1 << 16]).unwrap();
        s.flush().unwrap();
        block.push(t.elapsed());
        s.barrier().unwrap();
        total.push(t.elapsed());
    }
    drop(s);
    let _ = std::fs::remove_dir_all(&dir);
    (block, total)
}

fn main() {
    let mut args = std::env::args().skip(1);
    let chunks: usize = args.next().and_then(|a| a.parse().ok()).unwrap_or(512);
    let rounds: usize = args.next().and_then(|a| a.parse().ok()).unwrap_or(20);
    println!(
        "区块 {chunks}，轮数 {rounds}，CPU 线程 {:?}",
        std::thread::available_parallelism()
    );
    for (name, bg) in [("同步", false), ("后台", true)] {
        let (mut block, mut total) = run(bg, chunks, rounds);
        println!(
            "{name}: put+flush 阻塞 P50 {:?} P99 {:?}；到落盘 P50 {:?} P99 {:?}",
            pct(&mut block, 0.5),
            pct(&mut block, 0.99),
            pct(&mut total, 0.5),
            pct(&mut total, 0.99)
        );
    }
}
