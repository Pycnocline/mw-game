//! 光色的整行差分算法与逐光源求和的定义核对。

use mw_world::*;

fn registry() -> (Registry, Vec<BlockId>) {
    let mut r = Registry::new();
    let lamps = [
        (15, [255, 90, 10]),
        (15, WHITE),
        (6, [10, 250, 90]),
        (1, [3, 5, 255]),
        (9, [0, 0, 0]),
    ];
    // 再加几种，让“种类少”和“种类多”两条路都走到。
    let more = (0..8).map(|i| (4 + i, [35 * i, 250 - 30 * i, 90]));
    let lamps: Vec<(u8, [u8; 3])> = lamps.into_iter().chain(more).collect();
    let ids = lamps.iter().enumerate().map(|(i, &(level, color))| {
        r.register(BlockDef {
            emission: level,
            emission_color: color,
            ..BlockDef::solid(&format!("base:lamp{i}"), 1)
        })
        .unwrap()
    });
    let ids = ids.collect();
    (r, ids)
}

/// 定义：每个光源按剩余亮度加权，取平均后拉满最亮通道。
fn by_definition(lights: &[(BlockPos, BlockId)], r: &Registry, p: BlockPos) -> [u8; 3] {
    let (mut sum, mut total) = ([0u32; 3], 0);
    for &(l, id) in lights {
        let far = (l.x - p.x).abs() + (l.y - p.y).abs() + (l.z - p.z).abs();
        let w = (Coord::from(r.emission(id)) - far).max(0) as u32;
        total += w;
        for (s, c) in sum.iter_mut().zip(r.emission_color(id)) {
            *s += w * u32::from(c);
        }
    }
    if total == 0 {
        return WHITE;
    }
    let avg = sum.map(|s| s / total);
    let max = avg.into_iter().max().unwrap().max(1);
    avg.map(|v| (v * 255 / max) as u8)
}

#[test]
fn row_sums_match_the_per_light_definition() {
    let (r, ids) = registry();
    let home = ChunkPos::new(-1, 2, 0);
    let o = home.origin();
    let mut seed = 7u32;
    let mut below = |n: i32| {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        ((seed >> 8) % n as u32) as i32
    };
    for (pools, singles) in [(0, 1), (0, 12), (2, 6), (6, 40), (3, 900)] {
        let mut w = World::new();
        for c in home.neighbors26().into_iter().chain([home]) {
            w.insert_chunk(c, Chunk::default());
        }
        for _ in 0..pools {
            // 沿 x 的长池子，跨过区块边界。
            let (x, y, z) = (below(30) - 16, below(48) - 16, below(40) - 16);
            let id = ids[below(ids.len() as i32) as usize];
            for i in 0..18 * 5 {
                w.set_block(o.offset([x + i % 18, y, z + i / 18]), id);
            }
        }
        for _ in 0..singles {
            let at = [below(48) - 16, below(48) - 16, below(48) - 16];
            w.set_block(o.offset(at), ids[below(ids.len() as i32) as usize]);
        }
        // 收集范围是区块外 14 格。
        let mut lights = Vec::new();
        for i in 0..44 * 44 * 44 {
            let p = o.offset([i % 44 - 14, i / 44 % 44 - 14, i / (44 * 44) - 14]);
            let id = w.block(p).unwrap();
            if id != AIR {
                lights.push((p, id));
            }
        }
        let tint = TintField::collect(&w, &r, home);
        for i in 0..18 * 18 * 18 {
            let p = o.offset([i % 18 - 1, i / 18 % 18 - 1, i / 324 - 1]);
            assert_eq!(tint.at(p), by_definition(&lights, &r, p), "{p:?}");
        }
    }
}
