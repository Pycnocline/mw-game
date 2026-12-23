//! PR 2a 测试：`apply_region` 原子校验无部分写入与线程局部缓冲复用一致性。

use mw_world::*;

const STONE: BlockId = BlockId(1);
const GLOW: BlockId = BlockId(2);

fn setup() -> (Registry, u8) {
    let mut reg = Registry::new();
    reg.register(BlockDef::solid("base:stone", 1)).unwrap();
    let mut glow = BlockDef::solid("base:glow", 2);
    glow.emission = 14;
    reg.register(glow).unwrap();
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

fn fill_3x3x3() -> World {
    let mut w = World::new();
    for y in -1..=1 {
        for z in -1..=1 {
            for x in -1..=1 {
                w.insert_chunk(ChunkPos::new(x, y, z), Chunk::default());
            }
        }
    }
    w
}

#[test]
fn apply_region_is_atomic_when_last_chunk_revision_is_stale() {
    let (reg, _) = setup();
    let mut w = fill_3x3x3();
    let center = ChunkPos::new(0, 0, 0);
    let first = ChunkPos::new(-1, -1, -1);
    let last = ChunkPos::new(1, 1, 1);

    // 先算一遍光照让所有区块都有已知光照。
    FloodLight.update(&mut w, &reg);

    // 在 first 里构造发光变化，但暂不写回世界；基于修改后的快照算出 region。
    let mut snap = World::from_shared(w.share_around(center, 1));
    snap.set_block_with(BlockPos::new(-10, -10, -10), GLOW, &reg);
    let mut region = compute_region(&snap, &reg, center);
    // 把 region 的前 26 项修订号对齐到 w，只让最后一个区块 (1,1,1) 的修订号过期。
    for (n, rev) in region.revisions.iter_mut().enumerate().take(26) {
        let cp = ChunkPos::new(
            coord((n % 3) as i32 - 1),
            coord((n / 9) as i32 - 1),
            coord(((n / 3) % 3) as i32 - 1),
        );
        *rev = w.light_revision(cp);
    }
    region.revisions[26] = w.light_revision(last) + 999;

    let before_all: Vec<_> = (0..27usize)
        .map(|n| {
            let cp = ChunkPos::new(
                coord((n % 3) as i32 - 1),
                coord((n / 9) as i32 - 1),
                coord(((n / 3) % 3) as i32 - 1),
            );
            (cp, w.light_chunk(cp).cloned())
        })
        .collect();
    let _ = w.take_light_dirty();

    // 确认 region 对 first 确实有新值（否则测试没有区分度）。
    assert_ne!(region.levels[0].as_ref(), w.light_chunk(first));

    let changed = apply_region(&mut w, center, region);
    assert!(changed.is_empty(), "任何一项过期都必须整份丢弃");
    assert!(w.light_dirty(center), "丢弃后必须重排 center");
    for (cp, old) in before_all {
        assert_eq!(
            w.light_chunk(cp).cloned(),
            old,
            "区块 {cp:?} 不应被部分写入"
        );
    }
}

#[test]
fn apply_region_discards_when_previously_missing_chunk_loads() {
    let (reg, _) = setup();
    let mut w = fill_3x3x3();
    let center = ChunkPos::new(0, 0, 0);
    let missing = ChunkPos::new(1, 0, 0);
    w.remove_chunk(missing);
    let region = compute_region(&w, &reg, center);
    assert_eq!(region.revisions[2 + 3 + 9], 0);

    // 计算期间缺失区块被加载。
    w.insert_chunk(missing, Chunk::filled(STONE));
    let _ = w.take_light_dirty();
    let changed = apply_region(&mut w, center, region);
    assert!(changed.is_empty());
    assert!(w.light_dirty(center));
    assert!(w.light_chunk(ChunkPos::new(0, 0, 0)).is_none());
}

#[test]
fn compute_region_thread_local_reuse_has_no_cross_call_leak() {
    let (reg, water) = setup();
    let water_src = reg.fluid_block(water, 8).unwrap();
    let center = ChunkPos::new(0, 0, 0);

    // 依次在同一线程交替计算：发光体 -> 全黑实心 -> 全水 -> 全空气。
    let mut w_emit = fill_3x3x3();
    w_emit.set_block_with(BlockPos::new(5, 5, 5), GLOW, &reg);
    let r_emit = compute_region(&w_emit, &reg, center);

    let mut w_dark = World::new();
    for y in -1..=1 {
        for z in -1..=1 {
            for x in -1..=1 {
                w_dark.insert_chunk(ChunkPos::new(x, y, z), Chunk::filled(STONE));
            }
        }
    }
    let r_dark = compute_region(&w_dark, &reg, center);
    for l in r_dark.levels.iter().flatten() {
        assert!(l.iter().all(|&b| b == 0), "全实心世界不应残留发光缓冲");
    }

    let mut w_water = World::new();
    for y in -1..=1 {
        for z in -1..=1 {
            for x in -1..=1 {
                w_water.insert_chunk(ChunkPos::new(x, y, z), Chunk::filled(water_src));
            }
        }
    }
    let r_water = compute_region(&w_water, &reg, center);
    // 顶部外层水块天光为 15 - filter(1) = 14，方块光为 0。
    let top_chunk = r_water.levels[1 + 3 + 2 * 9].as_ref().unwrap();
    assert_eq!(top_chunk[LocalPos::new(8, 15, 8).index()] >> 4, 14);
    assert_eq!(top_chunk[LocalPos::new(8, 15, 8).index()] & 15, 0);

    // 再次计算全空世界，确认不会残留 water filter 或 dark opaque。
    let w_air = fill_3x3x3();
    let r_air = compute_region(&w_air, &reg, center);
    for l in r_air.levels.iter().flatten() {
        assert!(
            l.iter().all(|&b| b == 0xF0),
            "全空气世界应全部天光 15、方块光 0"
        );
    }
    // 再次验证最初的发光结果不空。
    assert!(r_emit.levels[13].as_ref().unwrap()[LocalPos::new(5, 5, 5).index()] & 15 == 14);
}
