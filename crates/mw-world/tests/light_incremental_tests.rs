//! 增量编辑光照与全量洪泛的对照：随机编辑序列后，逐格比较光照。
//! 参照物是把同一份方块放进全新世界、从头整区泛洪的结果。

use mw_world::*;

const STONE: BlockId = BlockId(1);
const LAMP: BlockId = BlockId(2);

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn range(&mut self, lo: i32, hi: i32) -> i32 {
        lo + (self.next() % (hi - lo) as u64) as i32
    }
}

fn registry() -> (Registry, BlockId) {
    let mut r = Registry::new();
    r.register(BlockDef::solid("base:stone", 1)).unwrap();
    r.register(BlockDef {
        opaque: false,
        emission: 14,
        ..BlockDef::solid("base:lamp", 2)
    })
    .unwrap();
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

/// 地表在 y=0..6，x<16 一侧低洼处灌水；地下 y=-6 有一条贯穿的坑道。
fn terrain(cp: ChunkPos, water: BlockId) -> Chunk {
    let mut c = Chunk::default();
    for lx in 0..16u8 {
        for lz in 0..16u8 {
            let (gx, gz) = (cp.x * 16 + lx as Coord, cp.z * 16 + lz as Coord);
            let h = ((gx * 7 + gz * 3).unsigned_abs() % 6) as i32 + 1;
            for ly in 0..16u8 {
                let gy = cp.y * 16 + ly as Coord;
                let id = if gy < coord(h - 1)
                    || gy < -8
                    || (gy < 0 && !(gy >= -7 && gz.rem_euclid(8) < 3))
                {
                    STONE
                } else if gy < 7 && gx < 16 && gy >= coord(h - 1) && cp.y >= 0 {
                    water
                } else {
                    AIR
                };
                c.set(LocalPos::new(lx, ly, lz), id);
            }
        }
    }
    c
}

fn build(water: BlockId) -> World {
    let mut w = World::new();
    for y in -1..=1 {
        for z in -1..=2 {
            for x in -1..=2 {
                let cp = ChunkPos::new(x, y, z);
                w.insert_chunk(cp, terrain(cp, water));
            }
        }
    }
    w
}

fn fresh_copy(w: &World, reg: &Registry) -> World {
    let mut f = World::new();
    for cp in w.loaded() {
        f.insert_chunk(cp, w.chunk(cp).unwrap().clone());
    }
    FloodLight.update(&mut f, reg);
    f
}

fn assert_same_light(a: &World, b: &World, ctx: &str) {
    for cp in a.loaded() {
        assert!(
            a.light_chunk(cp) == b.light_chunk(cp),
            "{ctx}: 区块 {cp:?} 光照与全量洪泛不一致"
        );
    }
}

fn random_edit(w: &mut World, reg: &Registry, rng: &mut Rng, water: BlockId) {
    let (x, z) = (rng.range(-16, 48), rng.range(-16, 48));
    let y = match rng.next() % 10 {
        0 => rng.range(-16, 0),
        1 => rng.range(7, 16),
        _ => rng.range(-1, 8),
    };
    let id = [STONE, AIR, AIR, water, LAMP, STONE][(rng.next() % 6) as usize];
    let p = BlockPos::new(coord(x), coord(y), coord(z));
    if rng.next() % 5 == 0 {
        w.set_block(p, id);
    } else {
        w.set_block_with(p, id, reg);
    }
}

fn run(seed: u64, steps: usize, batch: i32) {
    let (reg, water) = registry();
    let mut w = build(water);
    FloodLight.update(&mut w, &reg);
    let mut rng = Rng(seed);
    for step in 0..steps {
        for _ in 0..rng.range(1, batch + 1) {
            random_edit(&mut w, &reg, &mut rng, water);
        }
        FloodLight.update(&mut w, &reg);
        let reference = fresh_copy(&w, &reg);
        assert_same_light(&w, &reference, &format!("seed {seed} step {step}"));
    }
}

#[test]
fn single_edits_match_full_flood() {
    for seed in [1, 2, 3] {
        run(0x9E37_79B9_7F4A_7C15 ^ seed, 30, 1);
    }
}

#[test]
fn batched_edits_match_full_flood() {
    for seed in [4, 5, 6] {
        run(0xD1B5_4A32_D192_ED03 ^ seed, 25, 6);
    }
}

/// 水下、挖开贴水岩石、水源旁铺垫底这三类编辑逐步做，每步都比对。
#[test]
fn water_scenarios_match_full_flood() {
    let (reg, water) = registry();
    let mut w = build(water);
    FloodLight.update(&mut w, &reg);
    let mut edits: Vec<(BlockPos, BlockId)> = Vec::new();
    for i in 0..12 {
        let (x, z) = (2 + i, 3 + i * 2 % 11);
        edits.push((BlockPos::new(x, 3, z), STONE)); // 水下放方块
        edits.push((BlockPos::new(x, 3, z), AIR)); // 水下挖掉
        edits.push((BlockPos::new(15, 2, z), AIR)); // 挖开贴水的岩石
        edits.push((BlockPos::new(14, 1, z), STONE)); // 水旁铺垫底
        edits.push((BlockPos::new(16, 0, z), STONE));
        edits.push((BlockPos::new(x, 4, z), LAMP)); // 水下发光
    }
    for (n, (p, id)) in edits.into_iter().enumerate() {
        w.set_block_with(p, id, &reg);
        FloodLight.update(&mut w, &reg);
        assert_same_light(&w, &fresh_copy(&w, &reg), &format!("edit {n} at {p:?}"));
    }
}
