//! 单格编辑光照耗时参考，手动运行：
//! `cargo test --release -p mw-world --test bench_light_edit -- --ignored --nocapture`。
//! 稳定世界里反复编辑并同步更新光照，报告每次 `FloodLight::update` 的中位数与 P95：
//! 单格放置与破坏、逐格铺一条线、一次开挖一大片。末尾的光照摘要用来核对前后结果相同。
use mw_world::*;
use std::time::Instant;

const STONE: BlockId = BlockId(1);

fn registry() -> (Registry, BlockId) {
    let mut r = Registry::new();
    r.register(BlockDef::solid("base:stone", 1)).unwrap();
    let kind = r
        .register_fluid(FluidSpec {
            name: "base:water".into(),
            texture: 10,
            class: FluidClass::Water,
            max_flow: 7,
            tick_interval: 5,
            infinite: true,
            translucent: true,
            emission: 0,
            light_filter: 1,
        })
        .unwrap();
    let water = r.fluid_block(kind, 8).unwrap();
    (r, water)
}

/// 起伏地表，x 小于 0 的一侧浅水淹没低洼处。
fn terrain(x: i32, z: i32, water: BlockId) -> Chunk {
    let mut c = Chunk::default();
    for lx in 0..16u8 {
        for lz in 0..16u8 {
            let h = (lx as u32 * 7 + lz as u32 * 3 + (x * 3 + z * 5).unsigned_abs()) % 6;
            for ly in 0..h as u8 {
                c.set(LocalPos::new(lx, ly, lz), STONE);
            }
            if x < 0 {
                for ly in h as u8..6 {
                    c.set(LocalPos::new(lx, ly, lz), water);
                }
            }
        }
    }
    c
}

fn build(water: BlockId) -> World {
    let mut w = World::new();
    for z in -3i32..=3 {
        for x in -3i32..=3 {
            for y in -2..=1 {
                let c = match y {
                    ..=-1 => Chunk::filled(STONE),
                    0 => terrain(x, z, water),
                    _ => Chunk::default(),
                };
                w.insert_chunk(ChunkPos::new(coord(x), y, coord(z)), c);
            }
        }
    }
    w
}

fn report(name: &str, mut us: Vec<u128>) {
    us.sort_unstable();
    let (med, p95) = (us[us.len() / 2], us[us.len() * 95 / 100]);
    eprintln!("BENCH {name}: n={} median_us={med} p95_us={p95}", us.len());
}

#[test]
#[ignore]
fn bench_single_cell_edit() {
    let (reg, water) = registry();
    let mut w = build(water);
    FloodLight.update(&mut w, &reg);
    // (名称, 水平位置所在区块 x 范围, 高度)：陆上地表、水下、洞内（石层）。
    for (name, x0, y) in [
        ("land-surface", 8, 6),
        ("underwater", -40, 4),
        ("underground", 8, -5),
    ] {
        let mut us = Vec::new();
        for i in 0..200i32 {
            let p = BlockPos::new(coord(x0 + (i * 7) % 24), y, coord((i * 11) % 24 - 12));
            let old = w.block_or_air(p);
            let new = if old == STONE { AIR } else { STONE };
            w.set_block_with(p, new, &reg);
            let t = Instant::now();
            FloodLight.update(&mut w, &reg);
            us.push(t.elapsed().as_micros());
        }
        report(name, us);
    }
    eprintln!("BENCH light digest={:016x}", digest(&w));
}

/// 全部区块光照的逐格摘要。
fn digest(w: &World) -> u64 {
    let mut list: Vec<ChunkPos> = w.loaded().collect();
    list.sort_unstable();
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    for p in list {
        for &v in w.light_chunk(p).expect("已算过光照").iter() {
            hash = (hash ^ u64::from(v)).wrapping_mul(0x0100_0000_01b3);
        }
    }
    hash
}

/// 沿 x 方向贴地逐格铺石头，再逐格拆掉，每格更新一次光照。
#[test]
#[ignore]
fn bench_line_edit() {
    let (reg, water) = registry();
    let mut w = build(water);
    FloodLight.update(&mut w, &reg);
    let mut us = Vec::new();
    for round in 0..4 {
        for x in 0..48 {
            let p = BlockPos::new(x, 7, round / 2 * 5);
            w.set_block_with(p, if round % 2 == 0 { STONE } else { AIR }, &reg);
            let t = Instant::now();
            FloodLight.update(&mut w, &reg);
            us.push(t.elapsed().as_micros());
        }
    }
    report("line", us);
    eprintln!("BENCH light digest={:016x}", digest(&w));
}

/// 一次挖掉或填回地下的一整块，更新一次光照。8³ 走增量，16³ 超过增量上限走整区泛洪。
#[test]
#[ignore]
fn bench_bulk_edit() {
    let (reg, water) = registry();
    for side in [8, 16] {
        let mut w = build(water);
        FloodLight.update(&mut w, &reg);
        let mut us = Vec::new();
        for round in 0..40 {
            let id = if round % 2 == 0 { AIR } else { STONE };
            let x0 = 4 + round / 2 % 5;
            for i in 0..side * side * side {
                let d = [i % side, -(i / side % side), i / (side * side)];
                w.set_block_with(BlockPos::new(x0, 0, 2).offset(d), id, &reg);
            }
            let t = Instant::now();
            FloodLight.update(&mut w, &reg);
            us.push(t.elapsed().as_micros());
        }
        report(&format!("bulk-{side}"), us);
        eprintln!("BENCH light digest={:016x}", digest(&w));
    }
}
