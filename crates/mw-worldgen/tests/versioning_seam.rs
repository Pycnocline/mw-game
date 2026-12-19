//! 跨版本世界生成器钉选与区块接缝回归测试。

use mw_world::{Chunk, ChunkPos, Registry};
use mw_worldgen::access::{digest, ChunkAccess};
use mw_worldgen::hash::{hash3_versioned, GENERATOR_VERSION};
use mw_worldgen::versioning::{
    read_pin, write_pin, GeneratorCatalog, GeneratorPin, DEFAULT_PRESET,
};
use mw_worldgen::{GenCtx, Palette, Stage, WorldGen};
use std::collections::BTreeMap;

struct SyntheticV2Stage;

impl Stage for SyntheticV2Stage {
    fn name(&self) -> &'static str {
        "synthetic-v2"
    }

    fn apply(&self, ctx: &GenCtx, chunk: &mut dyn ChunkAccess) {
        let (ox, oy, oz) = chunk.origin();
        let h = hash3_versioned(2, ctx.seed, 777, ox, oy, oz);
        let x = ox + (h & 15) as i64;
        let y = oy + ((h >> 4) & 15) as i64;
        let z = oz + ((h >> 8) & 15) as i64;
        let next = if chunk.get(x, y, z) == Some(ctx.palette.stone) {
            ctx.palette.dirt
        } else {
            ctx.palette.stone
        };
        chunk.set(x, y, z, next);
    }
}

fn build_catalog() -> GeneratorCatalog<WorldGen> {
    let mut catalog = GeneratorCatalog::new();
    catalog
        .register(1, |seed, _preset| {
            let mut reg = Registry::new();
            let palette = Palette::register(&mut reg)?;
            Ok(WorldGen::standard(seed, palette))
        })
        .unwrap();
    catalog
        .register(2, |seed, _preset| {
            let mut reg = Registry::new();
            let palette = Palette::register(&mut reg)?;
            let mut gen = WorldGen::standard(seed, palette);
            gen.stages.push(Box::new(SyntheticV2Stage));
            Ok(gen)
        })
        .unwrap();
    catalog
}

#[test]
fn saved_v1_chunks_and_new_neighbors_keep_v1_pin_without_v2_seams() {
    let catalog = build_catalog();
    let seed = 9001_i64;
    let mut records = BTreeMap::new();

    // 旧存档没有 generator.version 记录时必须默认按 v1/standard 打开。
    let legacy_pin = read_pin(&records).unwrap();
    assert_eq!(legacy_pin.version, GENERATOR_VERSION);
    assert_eq!(legacy_pin.preset, DEFAULT_PRESET);

    let old_gen = catalog.create(&legacy_pin, seed).unwrap();
    let saved_pos = ChunkPos::new(0, 1, 0);
    let neighbor_pos = ChunkPos::new(1, 1, 0);
    let mut saved: BTreeMap<ChunkPos, Chunk> = BTreeMap::new();
    saved.insert(saved_pos, old_gen.chunk(saved_pos));
    let saved_digest = digest(&saved[&saved_pos]);

    // 重新打开后，即使目录中同时注册了 v2，已保存区块和相邻新区块仍须使用 v1。
    let reopened_gen = catalog.create(&read_pin(&records).unwrap(), seed).unwrap();
    let v2_gen = catalog
        .create(&GeneratorPin::new(2, "extended").unwrap(), seed)
        .unwrap();
    let fetched_saved = saved
        .get(&saved_pos)
        .cloned()
        .unwrap_or_else(|| reopened_gen.chunk(saved_pos));
    let fetched_neighbor = saved
        .get(&neighbor_pos)
        .cloned()
        .unwrap_or_else(|| reopened_gen.chunk(neighbor_pos));

    assert_eq!(digest(&fetched_saved), saved_digest);
    assert_eq!(
        digest(&fetched_neighbor),
        digest(&old_gen.chunk(neighbor_pos))
    );
    assert_ne!(
        digest(&fetched_neighbor),
        digest(&v2_gen.chunk(neighbor_pos))
    );

    // 显式钉选 v2 的世界也与 v1 隔离，不会互相污染。
    write_pin(&mut records, &GeneratorPin::new(2, "extended").unwrap());
    let pinned_v2 = catalog.create(&read_pin(&records).unwrap(), seed).unwrap();
    assert_eq!(
        digest(&pinned_v2.chunk(neighbor_pos)),
        digest(&v2_gen.chunk(neighbor_pos))
    );
}

#[test]
fn unknown_pinned_version_refuses_to_open_instead_of_falling_back() {
    let catalog = build_catalog();
    let mut records = BTreeMap::new();
    write_pin(&mut records, &GeneratorPin::new(3, "future").unwrap());

    let pin = read_pin(&records).unwrap();
    assert!(!catalog.supports(pin.version));
    let err = catalog
        .create(&pin, 123)
        .err()
        .expect("unknown version must fail");
    assert!(err.contains('3'), "error should mention version: {err}");
}
