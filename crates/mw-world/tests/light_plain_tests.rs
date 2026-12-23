//! 免泛洪写好的区块光照与上屏前的天光估值：分批、乱序放入区块，逐格对照整区泛洪。

use mw_world::*;

const STONE: BlockId = BlockId(1);
const LAMP: BlockId = BlockId(2);
const MURK: BlockId = BlockId(3);

fn registry() -> Registry {
    let mut r = Registry::new();
    r.register(BlockDef::solid("base:stone", 1)).unwrap();
    let clear = |name: &str| BlockDef {
        opaque: false,
        ..BlockDef::solid(name, 2)
    };
    let lamp = BlockDef {
        emission: 14,
        ..clear("base:lamp")
    };
    r.register(lamp).unwrap();
    let murk = BlockDef {
        light_filter: 2,
        ..clear("base:murk")
    };
    r.register(murk).unwrap();
    r
}

struct Rng(u32);
impl Rng {
    fn below(&mut self, n: u32) -> u32 {
        self.0 = self.0.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (self.0 >> 12) % n
    }
}

/// 随机区块：空气、实心、混合实心、带洞的顶盖、点着灯的空房、过滤光的一层。
fn chunk(rng: &mut Rng) -> Chunk {
    let kind = rng.below(10);
    let mut c = Chunk::filled(if (4..8).contains(&kind) { STONE } else { AIR });
    for _ in 0..match kind {
        7 => 300,
        8 => 2,
        _ => 0,
    } {
        let p = LocalPos::from_index(rng.below(4096) as usize);
        c.set(p, if kind == 8 { LAMP } else { AIR });
    }
    if kind == 9 {
        let id = [STONE, MURK][rng.below(2) as usize];
        for i in 0..256 {
            if rng.below(12) > 0 {
                c.set(LocalPos::from_index(5 * 256 + i), id);
            }
        }
    }
    c
}

/// 照流式加载的做法把待算区块算完：能当场写好的当场写，其余整区计算，次序随机。
fn settle(w: &mut World, reg: &Registry, rng: &mut Rng) -> usize {
    let mut waiting = Vec::new();
    let mut plain = 0;
    let mut idle = 0;
    loop {
        waiting.extend(w.take_light_dirty());
        waiting.sort_unstable();
        waiting.dedup();
        if waiting.is_empty() {
            return plain;
        }
        let pos = waiting.swap_remove(rng.below(waiting.len() as u32) as usize);
        idle += 1;
        match w.settle_plain_light(pos, reg) {
            PlainLight::Settled => plain += 1,
            PlainLight::Waiting => {
                assert!(idle < 100_000, "一直在等上方区块");
                waiting.push(pos);
            }
            PlainLight::No => {
                let region = compute_region(w, reg, pos);
                apply_region(w, pos, region);
            }
        }
    }
}

fn fresh(w: &World, reg: &Registry) -> World {
    let mut f = World::new();
    for p in w.loaded() {
        f.insert_chunk(p, w.chunk(p).unwrap().clone());
    }
    FloodLight.update(&mut f, reg);
    f
}

fn assert_same(w: &World, reg: &Registry, ctx: &str) {
    let f = fresh(w, reg);
    for p in w.loaded() {
        assert!(w.light_settled(p), "{ctx}：{p:?} 没算完");
        assert!(w.light_chunk(p) == f.light_chunk(p), "{ctx}：{p:?} 不一致");
    }
}

#[test]
fn shortcuts_match_full_flood_whatever_order_chunks_arrive_in() {
    let reg = registry();
    let mut plain = 0;
    for seed in 1..=4 {
        let mut rng = Rng(seed * 7919);
        let mut w = World::new();
        let mut list: Vec<ChunkPos> = (0..48)
            .map(|i| ChunkPos::new(i % 4, i / 16, i / 4 % 4))
            .collect();
        // 分三批到达，每批之间把光照算完，让先到的区块经历邻居缺失的阶段。
        for wave in 0..3 {
            for _ in 0..if wave == 2 { list.len() } else { 16 } {
                let p = list.swap_remove(rng.below(list.len() as u32) as usize);
                w.insert_chunk(p, chunk(&mut rng));
            }
            plain += settle(&mut w, &reg, &mut rng);
            assert_same(&w, &reg, &format!("种子 {seed} 第 {wave} 批"));
        }
        // 编辑、替换和卸载之后仍然一致。
        for step in 0..6 {
            let p = ChunkPos::new(
                coord(rng.below(4) as i32),
                coord(rng.below(3) as i32),
                coord(rng.below(4) as i32),
            );
            match step % 3 {
                0 => {
                    let o = p.origin();
                    let id = [STONE, AIR, LAMP][rng.below(3) as usize];
                    w.set_block_with(o.offset([0, 15, rng.below(16) as i32]), id, &reg);
                }
                1 => w.insert_chunk(p, chunk(&mut rng)),
                _ => drop(w.remove_chunk(p)),
            }
            plain += settle(&mut w, &reg, &mut rng);
            assert_same(&w, &reg, &format!("种子 {seed} 改动 {step}"));
        }
    }
    assert!(plain > 100, "多数区块应走免泛洪路径，只有 {plain}");
}

#[test]
fn the_estimate_is_never_brighter_and_exact_under_open_sky() {
    let reg = registry();
    for seed in 1..=4 {
        let mut rng = Rng(seed * 104_729);
        let mut w = World::new();
        for i in 0..45 {
            w.insert_chunk(ChunkPos::new(i % 3, i / 9, i / 3 % 3), chunk(&mut rng));
        }
        let center = ChunkPos::new(1, 1, 1);
        let mut parts = w.share_around(center, 1);
        let above = w.share_around(ChunkPos::new(1, 4, 1), 1);
        estimate_sky(&mut parts, &above, &reg);
        let done = fresh(&w, &reg);
        for part in &parts {
            let truth = done.light_chunk(part.pos).unwrap();
            let guess = part.light.as_deref().expect("没算过的都有估值");
            for (i, (&g, &t)) in guess.iter().zip(truth.iter()).enumerate() {
                assert!(
                    g >> 4 <= t >> 4 && g & 15 <= t & 15,
                    "{:?} 第 {i} 格",
                    part.pos
                );
                // 真实天光为 15 的格子只能来自正上方，估值必须相同。
                assert!(t >> 4 < 15 || g >> 4 == 15, "{:?} 第 {i} 格偏暗", part.pos);
            }
        }
    }
    // 已算过的区块原样保留。
    let mut w = World::new();
    w.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::default());
    FloodLight.update(&mut w, &reg);
    let mut parts = w.share_around(ChunkPos::new(0, 0, 0), 0);
    let before = parts[0].light.clone().unwrap();
    estimate_sky(&mut parts, &[], &reg);
    assert!(std::sync::Arc::ptr_eq(
        &before,
        parts[0].light.as_ref().unwrap()
    ));
}

/// 整块估算与逐格往上找的 [`World::light_or_sky`] 一致，列里缺区块、部分算过光照时也一样。
#[test]
fn the_estimate_matches_the_single_cell_version() {
    let reg = registry();
    for seed in 1..=12 {
        let mut rng = Rng(seed * 15_485_863);
        let mut w = World::new();
        let mut fill = |w: &mut World, share: u32| {
            for i in 0..54 {
                let p = ChunkPos::new(i % 3, i / 9, i / 3 % 3);
                if !w.is_loaded(p) && rng.below(100) < share {
                    w.insert_chunk(p, chunk(&mut rng));
                }
            }
        };
        fill(&mut w, 40);
        FloodLight.update(&mut w, &reg);
        fill(&mut w, 70);
        let mut parts = w.share_around(ChunkPos::new(1, 1, 1), 1);
        let above = w.share_around(ChunkPos::new(1, 4, 1), 1);
        estimate_sky(&mut parts, &above, &reg);
        for part in &parts {
            let guess = part.light.as_deref().expect("都有光照");
            for (i, &g) in guess.iter().enumerate() {
                let at = part.pos.origin().offset([
                    (i % 16) as i32,
                    (i / 256) as i32,
                    (i / 16 % 16) as i32,
                ]);
                let one = w.light_or_sky(at, &reg);
                assert_eq!((g >> 4, g & 15), (one.sky, one.block), "{seed} {at:?}");
            }
        }
    }
}

/// 与整区泛洪不同的区块。
fn wrong(w: &World, reg: &Registry) -> Vec<ChunkPos> {
    let mut full = World::new();
    for p in w.loaded() {
        full.insert_chunk(p, w.chunk(p).unwrap().clone());
    }
    FloodLight.update(&mut full, reg);
    w.loaded()
        .filter(|p| w.light_chunk(*p) != full.light_chunk(*p))
        .collect()
}

#[test]
fn replacing_a_lamp_chunk_with_air_clears_the_neighbours_lamplight() {
    let (reg, mut rng, mut w) = (registry(), Rng(5), World::new());
    let mut lamp = Chunk::filled(AIR);
    lamp.set(LocalPos::new(15, 8, 8), LAMP);
    w.insert_chunk(ChunkPos::new(0, 0, 0), lamp);
    w.insert_chunk(ChunkPos::new(1, 0, 0), Chunk::filled(AIR));
    settle(&mut w, &reg, &mut rng);
    w.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::filled(AIR));
    settle(&mut w, &reg, &mut rng);
    assert_eq!(wrong(&w, &reg), []);
}

#[test]
fn removing_a_roof_and_a_lamp_together_leaves_no_residue() {
    let (reg, mut rng, mut w) = (registry(), Rng(5), World::new());
    let (lamp, roof) = (ChunkPos::new(-1, 0, 0), ChunkPos::new(0, 2, 0));
    let open = ChunkPos::new(0, 0, 0);
    for i in 0..48 {
        let p = ChunkPos::new(i % 4 - 2, i / 16, i / 4 % 4 - 1);
        let solid = p == ChunkPos::new(-1, 0, 1);
        let mut c = Chunk::filled(if solid { STONE } else { AIR });
        if p == roof {
            for i in 0..256 {
                c.set(LocalPos::from_index(5 * 256 + i), STONE);
            }
        }
        if p == lamp {
            c.set(LocalPos::new(15, 8, 15), LAMP);
        }
        w.insert_chunk(p, c);
    }
    settle(&mut w, &reg, &mut rng);
    for i in 0..256 {
        w.set_block_with(roof.origin().offset([i % 16, 5, i / 16]), AIR, &reg);
    }
    w.set_block_with(lamp.origin().offset([15, 8, 15]), AIR, &reg);
    w.take_light_dirty();
    let region = compute_region(&w, &reg, roof);
    apply_region(&mut w, roof, region);
    let rest = w.take_light_dirty();
    assert_eq!(w.settle_plain_light(open, &reg), PlainLight::No);
    for p in [open, lamp] {
        let region = compute_region(&w, &reg, p);
        apply_region(&mut w, p, region);
    }
    rest.into_iter().for_each(|p| w.mark_light_dirty(p));
    settle(&mut w, &reg, &mut rng);
    assert_eq!(wrong(&w, &reg), []);
}
