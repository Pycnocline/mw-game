use std::sync::Arc;
use std::time::Instant;

use mw_world::*;

fn big_registry(n: u32) -> Registry {
    let mut r = Registry::new();
    for i in 1..n {
        r.register(BlockDef::solid(&format!("mod:block_{i}"), i))
            .unwrap();
    }
    r
}

#[test]
fn registry_holds_hundreds_of_thousands_of_blocks() {
    let r = big_registry(400_000);
    assert_eq!(r.len(), 400_000);
    assert_eq!(r.lookup("mod:block_399999"), Some(BlockId(399_999)));
    // 纹理编号同样超过 16 位。
    assert_eq!(r.def(BlockId(399_999)).unwrap().textures[0], 399_999);
    assert!(r.is_opaque(BlockId(250_000)));
}

#[test]
fn chunk_with_many_distinct_high_ids_stays_small() {
    let mut c = Chunk::default();
    for i in 0..CHUNK_VOLUME {
        c.set(LocalPos::from_index(i), BlockId(100_000 + i as u32 * 97));
    }
    for i in [0, 1, 2047, 4095] {
        assert_eq!(
            c.get(LocalPos::from_index(i)),
            BlockId(100_000 + i as u32 * 97)
        );
    }
    // 4096 种方块：调色板 4096 × 4 字节加每格 12 位（取整到 16 位）。
    assert!(c.heap_bytes() < 4096 * 4 + 4096 * 2 + 4096 * 4);
}

fn lighting_ms(r: &Registry) -> u128 {
    let mut w = World::new();
    for y in -1..=1 {
        for z in -1..=1 {
            for x in -1..=1 {
                let mut c = Chunk::default();
                c.set(LocalPos::new(1, 1, 1), BlockId(1));
                w.insert_chunk(ChunkPos::new(x, y, z), c);
            }
        }
    }
    let t = Instant::now();
    FloodLight.update(&mut w, r);
    t.elapsed().as_millis()
}

#[test]
fn light_cost_does_not_grow_with_registry_size() {
    let (small, big) = (big_registry(100), big_registry(400_000));
    let (a, b) = (lighting_ms(&small), lighting_ms(&big));
    assert!(b <= a * 3 + 200, "小注册表 {a} ms，大注册表 {b} ms");
}

fn registry_with(order: &[&str]) -> Registry {
    let mut r = Registry::new();
    for (i, n) in order.iter().enumerate() {
        r.register(BlockDef::solid(n, i as u32 + 1)).unwrap();
    }
    r
}

#[test]
fn saves_survive_a_different_registration_order() {
    let a = registry_with(&["base:stone", "base:dirt", "base:water"]);
    let (stone, dirt) = (
        a.lookup("base:stone").unwrap(),
        a.lookup("base:dirt").unwrap(),
    );
    let mut chunk = Chunk::default();
    chunk.set(LocalPos::new(0, 0, 0), stone);
    chunk.set(LocalPos::new(1, 0, 0), dirt);
    let saved = NameTable::from_registry(&a);
    assert_eq!(saved.names()[1], "base:stone");

    // 读档时的注册表顺序不同，还多了新方块。
    let b = registry_with(&["base:dirt", "mod:extra", "base:stone", "base:water"]);
    let remap = saved.remap_to(&b);
    assert!(remap.missing().is_empty() && !remap.is_identity());
    chunk.remap_blocks(|id| remap.apply(id));
    assert_eq!(
        chunk.get(LocalPos::new(0, 0, 0)),
        b.lookup("base:stone").unwrap()
    );
    assert_eq!(
        chunk.get(LocalPos::new(1, 0, 0)),
        b.lookup("base:dirt").unwrap()
    );
    assert_eq!(chunk.get(LocalPos::new(5, 5, 5)), AIR);
    assert!(NameTable::from_registry(&a).remap_to(&a).is_identity());
}

#[test]
fn unknown_names_become_air_and_are_reported() {
    let a = registry_with(&["base:stone", "mod:gone_a", "mod:gone_b"]);
    let mut chunk = Chunk::default();
    chunk.set(LocalPos::new(0, 0, 0), a.lookup("mod:gone_a").unwrap());
    chunk.set(LocalPos::new(1, 0, 0), a.lookup("mod:gone_b").unwrap());
    chunk.set(LocalPos::new(2, 0, 0), a.lookup("base:stone").unwrap());
    let b = registry_with(&["base:stone"]);
    let remap = NameTable::from_registry(&a).remap_to(&b);
    assert_eq!(remap.missing(), ["mod:gone_a", "mod:gone_b"]);
    // 两种缺失方块并成同一个空气，调色板需要合并。
    chunk.remap_blocks(|id| remap.apply(id));
    assert_eq!(chunk.get(LocalPos::new(0, 0, 0)), AIR);
    assert_eq!(chunk.get(LocalPos::new(1, 0, 0)), AIR);
    assert_eq!(chunk.get(LocalPos::new(2, 0, 0)), BlockId(1));
    assert_eq!(chunk.non_air(), 1);
}

#[test]
fn world_remap_marks_everything_for_rebuild() {
    let a = registry_with(&["base:stone", "base:dirt"]);
    let b = registry_with(&["base:dirt", "base:stone"]);
    let mut w = World::new();
    w.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::default());
    w.set_block(BlockPos::new(1, 1, 1), a.lookup("base:stone").unwrap());
    w.take_dirty();
    w.take_light_dirty();
    w.remap_blocks(&NameTable::from_registry(&a).remap_to(&b));
    assert_eq!(w.block(BlockPos::new(1, 1, 1)), b.lookup("base:stone"));
    assert_eq!(w.take_dirty(), vec![ChunkPos::new(0, 0, 0)]);
    assert_eq!(w.take_light_dirty(), vec![ChunkPos::new(0, 0, 0)]);
}

#[test]
fn identical_shapes_are_shared_across_families() {
    let mut r = Registry::new();
    let a = r
        .register_stateful(BlockDef::solid("mod:stairs_a", 1), StateKind::Stairs)
        .unwrap();
    let b = r
        .register_stateful(BlockDef::solid("mod:stairs_b", 2), StateKind::Stairs)
        .unwrap();
    let shape = |id: BlockId| match &r.def(id).unwrap().shape {
        Shape::Boxes(v) => v.clone(),
        Shape::Full => panic!("楼梯不是整格"),
    };
    for i in 0..8 {
        assert!(Arc::ptr_eq(
            &shape(BlockId(a.0 + i)),
            &shape(BlockId(b.0 + i))
        ));
    }
}
