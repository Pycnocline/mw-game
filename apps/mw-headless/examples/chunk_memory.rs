//! 起伏地形世界里区块方块数据与光照的常驻内存，并给出内容摘要供前后对照。
//! cargo run --release --locked -p mw-headless --example chunk_memory -- --radius-h 15
#![deny(missing_docs, unsafe_code)]

#[allow(dead_code, missing_docs)]
mod scale_curve {
    pub(super) mod alloc;
}

use mw_world::{ChunkPos, FloodLight, LightEngine, Registry, World};
use mw_worldgen::{Palette, WorldGen};
use scale_curve::alloc;
use std::time::Instant;

#[global_allocator]
static GLOBAL: alloc::CountingAlloc = alloc::CountingAlloc;

/// 固定种子与竖直范围（地表约在第 4 层区块），水平半径由参数给出。
const SEED: i64 = 7;
const LAYERS: std::ops::RangeInclusive<i32> = 0..=8;

fn fnv(hash: &mut u64, v: u64) {
    *hash = (*hash ^ v).wrapping_mul(0x0100_0000_01b3);
}

/// 全部方块与光照的逐格摘要，与内存表示无关。
fn digest(world: &World) -> (u64, u64) {
    let mut list: Vec<ChunkPos> = world.loaded().collect();
    list.sort_unstable();
    let (mut blocks, mut light) = (0xcbf2_9ce4_8422_2325u64, 0xcbf2_9ce4_8422_2325u64);
    for pos in list {
        for (_, id) in world.chunk(pos).expect("已加载").iter() {
            fnv(&mut blocks, u64::from(id.0));
        }
        if let Some(data) = world.light_chunk(pos) {
            data.iter().for_each(|&v| fnv(&mut light, u64::from(v)));
        }
    }
    (blocks, light)
}

fn main() {
    let mut radius = 15i32;
    let mut args = std::env::args().skip(1);
    while let Some(flag) = args.next() {
        match flag.as_str() {
            "--radius-h" => {
                radius = args
                    .next()
                    .and_then(|v| v.parse().ok())
                    .filter(|v| (1..=40).contains(v))
                    .expect("--radius-h 需要 1..=40 的整数");
            }
            _ => panic!("未知参数 {flag}"),
        }
    }
    let mut registry = Registry::new();
    let palette = Palette::register(&mut registry).expect("登记地形方块");
    let gen = WorldGen::standard(SEED, palette);

    alloc::start();
    let mut world = World::new();
    for y in LAYERS {
        for z in -radius..=radius {
            for x in -radius..=radius {
                let pos = ChunkPos::new(x, y, z);
                world.insert_chunk(pos, gen.chunk(pos));
            }
        }
    }
    drop((world.drain_events(), world.take_dirty()));
    let blocks_live = alloc::read().live;
    let start = Instant::now();
    FloodLight.update(&mut world, &registry);
    let light_ms = start.elapsed().as_millis();
    drop(world.take_dirty());
    let light_live = alloc::stop().live - blocks_live;

    let m = world.memory();
    let per = |total: i64| total as f64 / m.chunks.max(1) as f64;
    println!("seed={SEED} radius_h={radius} chunks={}", m.chunks);
    println!(
        "blocks: counted={} per_chunk={:.0} allocator_per_chunk={:.0}",
        m.block_bytes,
        per(m.block_bytes as i64),
        per(blocks_live)
    );
    println!(
        "light: counted={} per_chunk={:.0} allocator_per_chunk={:.0} flood_ms={light_ms}",
        m.light_bytes,
        per(m.light_bytes as i64),
        per(light_live)
    );
    let (blocks, light) = digest(&world);
    println!("digest: blocks={blocks:016x} light={light:016x}");
}
