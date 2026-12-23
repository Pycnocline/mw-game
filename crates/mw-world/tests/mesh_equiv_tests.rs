//! PR 3 等价性测试与基准：验证 18³ 快路径（含 `CoarseView`）、`TintField` 44³ 剪枝与去重计算等价。

use std::time::Instant;

use mw_world::*;

const STONE: BlockId = BlockId(1);
const GLASS: BlockId = BlockId(2);
const RED_LAMP: BlockId = BlockId(3);
const BLUE_LAMP: BlockId = BlockId(4);

/// 只实现 `block()`/`light()`、隐藏所有快路径钩子的包装，作为严格语义对照基线。
struct SlowView<'a>(&'a dyn BlockAccess);

impl BlockAccess for SlowView<'_> {
    fn block(&self, pos: BlockPos) -> Option<BlockId> {
        self.0.block(pos)
    }

    fn light(&self, pos: BlockPos) -> Light {
        self.0.light(pos)
    }
}

fn setup() -> (Registry, u8) {
    let mut reg = Registry::new();
    reg.register(BlockDef::solid("base:stone", 1)).unwrap();
    let mut glass = BlockDef::solid("base:glass", 2);
    (glass.opaque, glass.translucent) = (false, true);
    reg.register(glass).unwrap();
    let mut red = BlockDef::solid("base:red_lamp", 3);
    red.emission = 15;
    red.emission_color = [255, 40, 20];
    reg.register(red).unwrap();
    let mut blue = BlockDef::solid("base:blue_lamp", 4);
    blue.emission = 12;
    blue.emission_color = [30, 80, 255];
    reg.register(blue).unwrap();
    let water = reg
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
    (reg, water)
}

fn rich_world(reg: &Registry, water: u8) -> World {
    let src = reg.fluid_block(water, 8).unwrap();
    let f4 = reg.fluid_block(water, 4).unwrap();
    let mut w = World::new();
    for y in -1..=1 {
        for z in -1..=1 {
            for x in -1..=1 {
                w.insert_chunk(ChunkPos::new(x, y, z), Chunk::default());
            }
        }
    }
    for x in -4..20 {
        for z in -4..20 {
            w.set_block_with(BlockPos::new(x, 4, z), STONE, reg);
            if (x + z) % 5 == 0 {
                w.set_block_with(BlockPos::new(x, 5, z), GLASS, reg);
            }
            if (x + z) % 7 == 0 {
                w.set_block_with(BlockPos::new(x, 5, z), STONE, reg);
            }
        }
    }
    // 水池与边界灯（精确踩到 44³ 边界：-14 与 29 应命中，-15 与 30 应忽略）。
    w.set_block_with(BlockPos::new(3, 5, 3), src, reg);
    w.set_block_with(BlockPos::new(4, 5, 3), f4, reg);
    w.set_block_with(BlockPos::new(-14, 5, 5), RED_LAMP, reg);
    w.set_block_with(BlockPos::new(-15, 5, 5), BLUE_LAMP, reg);
    w.set_block_with(BlockPos::new(29, 5, 5), BLUE_LAMP, reg);
    w.set_block_with(BlockPos::new(30, 5, 5), RED_LAMP, reg);
    w.set_block_with(BlockPos::new(10, 6, 10), RED_LAMP, reg);
    w.set_block_with(BlockPos::new(18, 6, 10), BLUE_LAMP, reg);
    FloodLight.update(&mut w, reg);
    w
}

#[test]
fn fast_path_meshes_match_slow_view_vertex_and_index_exactly() {
    let (reg, water) = setup();
    let w = rich_world(&reg, water);
    let slow = SlowView(&w);
    let cp = ChunkPos::new(0, 0, 0);

    assert_eq!(
        FaceCullMesher.mesh(&w, &reg, cp),
        FaceCullMesher.mesh(&slow, &reg, cp)
    );
    assert_eq!(
        GreedyMesher.mesh(&w, &reg, cp),
        GreedyMesher.mesh(&slow, &reg, cp)
    );
}

#[test]
fn coarse_view_fast_path_matches_slow_view_without_seam_or_tint_leak() {
    let (reg, water) = setup();
    let w = rich_world(&reg, water);
    let cp = ChunkPos::new(0, 0, 0);
    // 把 (+1, 0, 0) 设为粗区块：其中含有一盏 BLUE_LAMP，接缝面必须露出来且不应漏蓝光色调。
    let is_coarse = |c: ChunkPos| c == ChunkPos::new(1, 0, 0);
    let fast_coarse = CoarseView::new(&w, &is_coarse);
    let slow_view = SlowView(&w);
    let slow_coarse = CoarseView::new(&slow_view, &is_coarse);

    assert_eq!(
        FaceCullMesher.mesh(&fast_coarse, &reg, cp),
        FaceCullMesher.mesh(&slow_coarse, &reg, cp)
    );
    assert_eq!(
        GreedyMesher.mesh(&fast_coarse, &reg, cp),
        GreedyMesher.mesh(&slow_coarse, &reg, cp)
    );

    // 边界 x=15 的石头在粗区块侧必须生成朝 +X 的面。
    let m = FaceCullMesher.mesh(&fast_coarse, &reg, cp);
    assert!(m.opaque.vertices.iter().any(|v| v.pos[0] == 16.0));
}

#[test]
fn tint_field_pruning_matches_slow_44_cubed_scan() {
    let (reg, water) = setup();
    let w = rich_world(&reg, water);
    let slow = SlowView(&w);
    let cp = ChunkPos::new(0, 0, 0);
    let t_fast = TintField::collect(&w, &reg, cp);
    let t_slow = TintField::collect(&slow, &reg, cp);
    for z in 0..16 {
        for x in 0..16 {
            let p = BlockPos::new(x, 6, z);
            assert_eq!(t_fast.at(p), t_slow.at(p), "tint mismatch at {p:?}");
        }
    }
    // (-14, 5, 5) 在 44³ 内，(-15, 5, 5) 在外；(0, 5, 5) 距离 (-14, 5, 5) 为 14，权重 15-14=1。
    assert_eq!(t_fast.at(BlockPos::new(0, 5, 5)), [255, 40, 20]);
}

fn mesh_hash(m: &ChunkMesh) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    let mut mix = |b: &[u8]| {
        for &x in b {
            h ^= u64::from(x);
            h = h.wrapping_mul(0x0100_0000_01b3);
        }
    };
    for part in [&m.opaque, &m.translucent] {
        mix(&(part.vertices.len() as u64).to_le_bytes());
        for v in &part.vertices {
            for f in v.pos {
                mix(&f.to_bits().to_le_bytes());
            }
            for f in v.uv {
                mix(&f.to_bits().to_le_bytes());
            }
            mix(&[v.face, v.sky_light, v.block_light, v.ao, v.flags]);
            mix(&v.texture.to_le_bytes());
            mix(&v.tint);
        }
        mix(&(part.indices.len() as u64).to_le_bytes());
        for i in &part.indices {
            mix(&i.to_le_bytes());
        }
    }
    h
}

#[test]
fn shaped_block_and_golden_hash_match_slow_view() {
    let (mut reg, water) = setup();
    let mut slab = BlockDef::solid("base:slab", 5);
    slab.opaque = false;
    slab.shape = Shape::Boxes(vec![Aabb::new([0; 3], [32, 16, 32])].into());
    let slab_id = reg.register(slab).unwrap();
    let mut w = rich_world(&reg, water);
    w.set_block_with(BlockPos::new(6, 5, 6), slab_id, &reg);
    FloodLight.update(&mut w, &reg);
    let slow = SlowView(&w);
    let cp = ChunkPos::new(0, 0, 0);
    let cull_f = FaceCullMesher.mesh(&w, &reg, cp);
    let cull_s = FaceCullMesher.mesh(&slow, &reg, cp);
    let greedy_f = GreedyMesher.mesh(&w, &reg, cp);
    let greedy_s = GreedyMesher.mesh(&slow, &reg, cp);
    assert_eq!(cull_f, cull_s);
    assert_eq!(greedy_f, greedy_s);
    let (ch, gh) = (mesh_hash(&cull_f), mesh_hash(&greedy_f));
    assert_eq!(ch, mesh_hash(&cull_s));
    assert_eq!(gh, mesh_hash(&greedy_s));
    // 水的顶面 uv 改放流速后重算过；去掉这一项，和改之前的网格逐位相同。
    assert_eq!(ch, 0x1c39_e1a1_9a0c_84f7, "FaceCullMesher golden hash");
    assert_eq!(gh, 0x79bd_1061_7edb_ad8f, "GreedyMesher golden hash");
}

#[test]
#[ignore]
fn bench_meshing_suite() {
    let (reg, water) = setup();
    let w = rich_world(&reg, water);
    let cp = ChunkPos::new(0, 0, 0);
    let iters = 200;
    let t0 = Instant::now();
    for _ in 0..iters {
        std::hint::black_box(FaceCullMesher.mesh(&w, &reg, cp));
    }
    let cull_us = t0.elapsed().as_secs_f64() * 1e6 / iters as f64;
    let t1 = Instant::now();
    for _ in 0..iters {
        std::hint::black_box(GreedyMesher.mesh(&w, &reg, cp));
    }
    let greedy_us = t1.elapsed().as_secs_f64() * 1e6 / iters as f64;
    let t2 = Instant::now();
    for _ in 0..iters {
        std::hint::black_box(TintField::collect(&w, &reg, cp));
    }
    let tint_us = t2.elapsed().as_secs_f64() * 1e6 / iters as f64;
    let slow = SlowView(&w);
    let ts0 = Instant::now();
    for _ in 0..iters {
        std::hint::black_box(FaceCullMesher.mesh(&slow, &reg, cp));
    }
    let slow_cull_us = ts0.elapsed().as_secs_f64() * 1e6 / iters as f64;
    let ts1 = Instant::now();
    for _ in 0..iters {
        std::hint::black_box(GreedyMesher.mesh(&slow, &reg, cp));
    }
    let slow_greedy_us = ts1.elapsed().as_secs_f64() * 1e6 / iters as f64;
    let ts2 = Instant::now();
    for _ in 0..iters {
        std::hint::black_box(TintField::collect(&slow, &reg, cp));
    }
    let slow_tint_us = ts2.elapsed().as_secs_f64() * 1e6 / iters as f64;
    eprintln!(
        "BENCH_MESH fast_cull_us={cull_us:.1} slow_cull_us={slow_cull_us:.1} \
fast_greedy_us={greedy_us:.1} slow_greedy_us={slow_greedy_us:.1} \
fast_tint_us={tint_us:.1} slow_tint_us={slow_tint_us:.1}"
    );
}
