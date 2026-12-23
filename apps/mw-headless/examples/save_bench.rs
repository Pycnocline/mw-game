//! 存档主线程阻塞、写放大与校验和基准。
//!
//! 用法：`cargo run --release -p mw-headless --example save_bench -- [区块数=512] [轮数=20]`
//! 输出主线程在 `put`+`flush` 上的阻塞 P50/P99、`barrier` 等落盘耗时、单格改动写放大与校验耗时。

use mw_save::inspect::inspect;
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

fn registry() -> Registry {
    let mut reg = Registry::new();
    reg.register(BlockDef::solid("base:stone", 1)).unwrap();
    reg.register(BlockDef::solid("base:dirt", 2)).unwrap();
    reg
}

fn run(background: bool, chunks: usize, rounds: usize) -> (Vec<Duration>, Vec<Duration>) {
    let dir = std::env::temp_dir().join(format!("mw-save-bench-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let reg = registry();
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

fn bench_single_edit(rounds: usize) -> (u64, u64, Duration, Duration) {
    let dir = std::env::temp_dir().join(format!("mw-save-bench-edit-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut s = DirStore::create(&dir, &registry(), WorldMeta::default()).unwrap();
    // 填满一个 8x8x8 区域（512 个区块）。
    for i in 0..512usize {
        s.put(
            ChunkPos::new((i % 8) as i32, ((i / 8) % 8) as i32, (i / 64) as i32),
            &chunk(i),
        );
    }
    s.flush().unwrap();
    let base_bytes = inspect(&dir)
        .unwrap()
        .parts
        .get("地形")
        .map_or(0, |p| p.bytes);
    let mut written_total = 0u64;
    let mut times = Vec::with_capacity(rounds);
    for round in 0..rounds {
        let mut c = chunk(0);
        c.set(
            LocalPos::from_index(round % 4096),
            BlockId(if round % 2 == 0 { 1 } else { 2 }),
        );
        let t = Instant::now();
        s.put(ChunkPos::new(0, 0, 0), &c);
        s.flush().unwrap();
        times.push(t.elapsed());
        let rep = inspect(&dir).unwrap();
        written_total += rep.parts.get("地形").map_or(0, |p| p.written);
    }
    drop(s);
    let _ = std::fs::remove_dir_all(&dir);
    let p50 = pct(&mut times, 0.5);
    let p99 = pct(&mut times, 0.99);
    (base_bytes, written_total, p50, p99)
}

fn bench_checksum() {
    let buf: Vec<u8> = (0..(1 << 20))
        .map(|i: usize| (i.wrapping_mul(31) ^ (i >> 7)) as u8)
        .collect();
    let iters = 200;
    for (name, f) in [
        (
            "FNV-1a-32",
            (|b: &[u8]| u64::from(mw_save::fnv1a_32(b))) as fn(&[u8]) -> u64,
        ),
        ("Fast64", mw_save::fast_checksum64),
    ] {
        let t = Instant::now();
        let mut acc = 0u64;
        for _ in 0..iters {
            acc ^= f(&buf);
        }
        let dt = t.elapsed();
        let mb_s = (buf.len() as f64 * iters as f64 / (1024.0 * 1024.0)) / dt.as_secs_f64();
        println!(
            "校验 {name} (1MiB x {iters}): 总计 {dt:?}，单次 {:?}，吞吐 {mb_s:.1} MiB/s (acc={acc:x})",
            dt / iters
        );
    }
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
    let (base, written, p50, p99) = bench_single_edit(rounds);
    let avg = written / rounds.max(1) as u64;
    let ratio = if base == 0 {
        0.0
    } else {
        avg as f64 / base as f64 * 100.0
    };
    println!(
        "单格改动(512区块区域 x {rounds}轮): 基线 {base}B，累计写入 {written}B，均写 {avg}B ({ratio:.2}% of region)，阻塞 P50 {p50:?} P99 {p99:?}"
    );
    bench_checksum();
}
