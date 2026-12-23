//! 读单格方块与光照、放入区块、网格化的耗时参考，手动运行：
//! `cargo test --release -p mw-world --test bench_read -- --ignored --nocapture`。
//! 只用稳定的公开接口，同一份文件可以放到旧提交上对照。
use mw_world::*;
use std::hint::black_box;
use std::time::Instant;

const SIDE: i32 = 4;

/// 起伏地表混几种方块，地下零星夹矿，约 4 位宽。
fn cell(x: i32, y: i32, z: i32) -> BlockId {
    let h = 20 + (x * 7 + z * 3).rem_euclid(6) + (x / 9 + z / 7).rem_euclid(5);
    let ore =
        (x.wrapping_mul(73_856_093) ^ y.wrapping_mul(19_349_663) ^ z.wrapping_mul(83_492_791))
            .rem_euclid(211);
    match y {
        _ if y > h => AIR,
        _ if y > h - 3 => BlockId(2),
        _ if ore < 6 => BlockId(3 + ore as u32),
        _ => BlockId(1),
    }
}

fn chunk(pos: ChunkPos) -> Chunk {
    let mut c = Chunk::default();
    let o = pos.origin();
    for i in 0..CHUNK_VOLUME {
        let p = LocalPos::from_index(i);
        c.set(
            p,
            cell(
                delta(o.x, 0) + p.x as i32,
                delta(o.y, 0) + p.y as i32,
                delta(o.z, 0) + p.z as i32,
            ),
        );
    }
    c
}

/// 取 9 次里的中位数，单位纳秒。
fn median(mut f: impl FnMut() -> u128) -> u128 {
    let mut runs: Vec<u128> = (0..9).map(|_| f()).collect();
    runs.sort_unstable();
    runs[4]
}

#[test]
#[ignore]
fn bench_reads() {
    let mut reg = Registry::new();
    for i in 1..9 {
        reg.register(BlockDef::solid(&format!("base:b{i}"), i))
            .unwrap();
    }
    let mut list = Vec::new();
    for y in 0..3 {
        for z in 0..SIDE {
            for x in 0..SIDE {
                list.push(ChunkPos::new(coord(x), y, coord(z)));
            }
        }
    }
    let chunks: Vec<Chunk> = list.iter().map(|&p| chunk(p)).collect();
    let insert = median(|| {
        let mut w = World::new();
        let copies = chunks.clone();
        let t = Instant::now();
        for (&p, c) in list.iter().zip(copies) {
            w.insert_chunk(p, c);
        }
        t.elapsed().as_nanos() / list.len() as u128
    });
    let mut w = World::new();
    for (&p, c) in list.iter().zip(&chunks) {
        w.insert_chunk(p, c.clone());
    }
    FloodLight.update(&mut w, &reg);

    // 打散的坐标序列，避免只命中同一行。
    let n = 1_000_000u32;
    let at = |i: u32| {
        let h = i.wrapping_mul(2_654_435_761);
        BlockPos::new(
            (h & 63) as Coord,
            (h >> 8 & 31) as Coord,
            (h >> 16 & 63) as Coord,
        )
    };
    let per = |t: Instant| t.elapsed().as_nanos() * 100 / u128::from(n);
    let block = median(|| {
        let t = Instant::now();
        (0..n).for_each(|i| {
            black_box(w.block(at(i)));
        });
        per(t)
    });
    let light = median(|| {
        let t = Instant::now();
        (0..n).for_each(|i| {
            black_box(w.light(at(i)));
        });
        per(t)
    });
    let scan = median(|| {
        let t = Instant::now();
        for &p in &list {
            black_box(
                w.chunk(p)
                    .unwrap()
                    .iter()
                    .map(|(_, b)| b.0 as u64)
                    .sum::<u64>(),
            );
        }
        t.elapsed().as_nanos() / list.len() as u128
    });
    let mesh = median(|| {
        let t = Instant::now();
        for &p in &list {
            black_box(GreedyMesher.mesh(&w, &reg, p));
        }
        t.elapsed().as_nanos() / list.len() as u128
    });
    eprintln!("BENCH insert_ns_per_chunk={insert} block_ns_x100={block} light_ns_x100={light}");
    eprintln!("BENCH scan_ns_per_chunk={scan} mesh_ns_per_chunk={mesh}");
}
