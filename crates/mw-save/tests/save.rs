use mw_save::{decode_chunk, encode_chunk, ChunkStore, DirStore, SavedSource, WorldMeta};
use mw_world::{
    BlockDef, BlockId, BlockPos, BlockRegistry, Chunk, ChunkPos, ChunkSource, IdRemap, NameTable,
    Registry, World, AIR,
};
use mw_worldgen::{decode_overrides, encode_overrides, Palette, WorldGen};
use std::path::PathBuf;

fn temp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("mw-save-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    d
}

fn registry(order: &[&str]) -> Registry {
    let mut r = Registry::new();
    for (i, n) in order.iter().enumerate() {
        r.register(BlockDef::solid(&format!("base:{n}"), i as u32 + 1))
            .unwrap();
    }
    r
}

fn identity(r: &Registry) -> IdRemap {
    NameTable::from_registry(r).remap_to(r)
}

fn mixed() -> Chunk {
    let mut c = Chunk::filled(BlockId(1));
    for i in [0, 5, 77, 4095] {
        c.set(mw_world::LocalPos::from_index(i), BlockId(2));
    }
    c
}

#[test]
fn chunk_codec_roundtrips_uniform_and_mixed() {
    let r = registry(&["stone", "dirt"]);
    let id = |b: BlockId| b;
    for c in [Chunk::filled(AIR), Chunk::filled(BlockId(2)), mixed()] {
        let back = decode_chunk(&encode_chunk(&c, &id), &identity(&r)).unwrap();
        assert!(c.iter().eq(back.iter()));
    }
    assert!(decode_chunk(&[1, 2, 3], &identity(&r)).is_err());
    assert!(decode_chunk(&[], &identity(&r)).is_err());
}

#[test]
fn meta_roundtrips_with_odd_record_text() {
    let r = registry(&["stone"]);
    let mut m = WorldMeta {
        seed: -17,
        names: NameTable::from_registry(&r),
        spawn: Some([-3, 70, 12]),
        ..WorldMeta::default()
    };
    m.records
        .insert("guarantee v1".into(), "a b\nc\\d\r\n".into());
    m.records.insert("empty".into(), String::new());
    assert_eq!(WorldMeta::from_text(&m.to_text()).unwrap(), m);
    assert!(WorldMeta::from_text("mw-world-save 99\nseed 1\n").is_err());
    assert!(WorldMeta::from_text("garbage").is_err());
}

#[test]
fn edited_chunks_survive_reopen_even_when_registry_order_changes() {
    let dir = temp("reorder");
    let old = registry(&["stone", "dirt"]);
    let mut store = DirStore::create_legacy(&dir, &old, WorldMeta::default()).unwrap();
    let (a, b) = (ChunkPos::new(0, 0, 0), ChunkPos::new(-9, 3, 17));
    store.put(a, &mixed());
    store.put(b, &Chunk::filled(BlockId(2)));
    store.flush().unwrap();
    // 重新登记：顺序对调，还多了一个新方块。
    let new = registry(&["dirt", "sand", "stone"]);
    let mut store = DirStore::open(&dir, &new).unwrap();
    let (stone, dirt) = (new.lookup("base:stone"), new.lookup("base:dirt"));
    let got = store.get(a).unwrap().unwrap();
    assert_eq!(got.get(mw_world::LocalPos::from_index(0)), dirt.unwrap());
    assert_eq!(got.get(mw_world::LocalPos::from_index(1)), stone.unwrap());
    let got_b = store.get(b).unwrap().unwrap();
    assert_eq!(got_b.uniform(), dirt);
    assert!(store.get(ChunkPos::new(1, 1, 1)).unwrap().is_none());
    // 在新注册表下再写一个含新方块的区块，再读回。
    let sand = new.lookup("base:sand").unwrap();
    store.put(ChunkPos::new(2, 2, 2), &Chunk::filled(sand));
    store.flush().unwrap();
    let mut store = DirStore::open(&dir, &new).unwrap();
    assert_eq!(
        store
            .get(ChunkPos::new(2, 2, 2))
            .unwrap()
            .unwrap()
            .uniform(),
        Some(sand)
    );
    assert_eq!(
        store
            .get(a)
            .unwrap()
            .unwrap()
            .get(mw_world::LocalPos::from_index(0)),
        dirt.unwrap()
    );
    assert!(store.missing_blocks().is_empty());
    // 去掉一个方块：读成空气并报告。
    let fewer = registry(&["stone"]);
    let mut store = DirStore::open(&dir, &fewer).unwrap();
    assert_eq!(store.get(b).unwrap().unwrap().uniform(), Some(AIR));
    assert!(store.missing_blocks().iter().any(|n| n == "base:dirt"));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn corrupt_region_is_kept_aside_and_does_not_block_loading() {
    let dir = temp("corrupt");
    let r = registry(&["stone"]);
    let mut store = DirStore::create_legacy(&dir, &r, WorldMeta::default()).unwrap();
    store.put(ChunkPos::new(0, 0, 0), &Chunk::filled(BlockId(1)));
    store.flush().unwrap();
    let file = dir.join("r.0.0.0.mwr");
    let mut bytes = std::fs::read(&file).unwrap();
    let n = bytes.len() / 2;
    bytes[n] ^= 0xff;
    std::fs::write(&file, bytes).unwrap();
    let mut store = DirStore::open(&dir, &r).unwrap();
    assert!(store.get(ChunkPos::new(0, 0, 0)).unwrap().is_none());
    assert_eq!(store.problems().len(), 1);
    assert!(dir.join("r.0.0.0.corrupt").exists());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn world_edits_are_saved_and_untouched_chunks_regenerate_identically() {
    let dir = temp("world");
    let mut reg = Registry::new();
    let palette = Palette::register(&mut reg).unwrap();
    let gen = WorldGen::standard(7, palette.clone());
    let p = ChunkPos::new(1, 3, -2);
    let q = ChunkPos::new(0, 0, 0);
    let spot = BlockPos::new(20, 50, -30);
    assert_eq!(spot.chunk(), p);
    // 玩家改一个方块，只有这个区块被记为改动。
    let mut world = World::new();
    world.insert_chunk(p, gen.chunk(p));
    world.insert_chunk(q, gen.chunk(q));
    world.take_modified();
    world.set_block(spot, palette.log);
    assert_eq!(world.take_modified(), vec![p]);
    let meta = WorldMeta {
        seed: 7,
        spawn: Some([1, 2, 3]),
        ..WorldMeta::default()
    };
    let mut store = DirStore::create_legacy(&dir, &reg, meta).unwrap();
    store.put(p, world.chunk(p).unwrap());
    store
        .update_meta(|m| {
            m.records.insert(
                "overrides".into(),
                encode_overrides(&[mw_worldgen::specialty::Override {
                    specialty: 1,
                    x: -4,
                    z: 9,
                }]),
            );
        })
        .unwrap();
    store.flush().unwrap();
    // 重开：元数据、改过的区块、没改过的区块。
    let store = DirStore::open(&dir, &reg).unwrap();
    assert_eq!(store.meta().seed, 7);
    assert_eq!(store.meta().spawn, Some([1, 2, 3]));
    let ov = decode_overrides(&store.meta().records["overrides"]).unwrap();
    assert_eq!((ov[0].specialty, ov[0].x, ov[0].z), (1, -4, 9));
    let source = SavedSource::new(WorldGen::standard(7, palette.clone()), store);
    assert_eq!(source.generate(p).get(spot.local()), palette.log);
    assert!(source.generate(q).iter().eq(gen.chunk(q).iter()));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn override_text_rejects_malformed_lines() {
    assert!(decode_overrides("1 2\n").is_none());
    assert!(decode_overrides("1 2 3 4\n").is_none());
    assert!(decode_overrides("a b c\n").is_none());
    assert_eq!(decode_overrides("").unwrap(), vec![]);
}

#[test]
fn flush_bounds_the_decoded_region_cache_without_losing_data() {
    let dir = temp("region-cache");
    let r = registry(&["stone", "dirt"]);
    let mut store = DirStore::create_legacy(&dir, &r, WorldMeta::default()).unwrap();
    // 区域边长 8 个区块：每隔 8 个区块落在不同区域。
    let spots: Vec<ChunkPos> = (0..200).map(|i| ChunkPos::new(i * 8, 0, 0)).collect();
    for &p in &spots {
        store.put(p, &mixed());
    }
    store.flush().unwrap();
    assert!(
        store.cached_regions() <= 64,
        "缓存 {}",
        store.cached_regions()
    );
    for &p in &spots {
        assert!(store.get(p).unwrap().unwrap().iter().eq(mixed().iter()));
    }
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn flush_does_not_rewrite_unchanged_world_txt() {
    let dir = temp("meta-once");
    let r = registry(&["stone", "dirt"]);
    let mut store = DirStore::create_legacy(&dir, &r, WorldMeta::default()).unwrap();
    store.put(ChunkPos::new(0, 0, 0), &mixed());
    store.update_meta(|m| m.seed = 11).unwrap();
    // 把磁盘上的 world.txt 换成哨兵：元数据没变时 flush 不该再写它。
    let meta_file = dir.join("world.txt");
    std::fs::write(&meta_file, b"sentinel").unwrap();
    store.flush().unwrap();
    assert_eq!(std::fs::read(&meta_file).unwrap(), b"sentinel");
    // 元数据变了，flush 仍要先写元数据。
    store.put(ChunkPos::new(1, 0, 0), &mixed());
    store.update_meta(|m| m.seed = 12).unwrap();
    std::fs::write(&meta_file, b"sentinel").unwrap();
    store.update_meta(|m| m.seed = 13).unwrap();
    store.flush().unwrap();
    assert_ne!(std::fs::read(&meta_file).unwrap(), b"sentinel");
    assert_eq!(DirStore::open(&dir, &r).unwrap().meta().seed, 13);
    let _ = std::fs::remove_dir_all(dir);
}
