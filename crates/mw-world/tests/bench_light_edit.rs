//! 单格编辑光照耗时参考，手动运行：
//! `cargo test --release -p mw-world --test bench_light_edit -- --ignored --nocapture`。
//! 稳定世界里反复编辑一格并同步更新光照，报告每次 `FloodLight::update` 的中位数与 P95。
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
                w.insert_chunk(ChunkPos::new(x, y, z), c);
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
            let p = BlockPos::new(x0 + (i * 7) % 24, y, (i * 11) % 24 - 12);
            let old = w.block_or_air(p);
            let new = if old == STONE { AIR } else { STONE };
            w.set_block_with(p, new, &reg);
            let t = Instant::now();
            FloodLight.update(&mut w, &reg);
            us.push(t.elapsed().as_micros());
        }
        report(name, us);
    }
}
