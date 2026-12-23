//! 干净区块 LRU 缓存与 `ChunkStreamer` 集成单元测试。

use super::*;
use crate::{ChunkStreamer, StreamConfig};
use mw_coord::Coord;
use mw_world::{
    BlockDef, BlockId, BlockPos, ChunkSource, FaceCullMesher, LocalPos, Registry, CHUNK_VOLUME,
};
use mw_worldgen::guarantee::GuaranteePreset;
use mw_worldgen::{new_world, Palette, SpawnPreset};
use std::sync::atomic::{AtomicUsize, Ordering};

/// 与存档 `encode_chunk` 一致的游程编码，用于测试逐字节核对。
fn encode_rle(chunk: &Chunk) -> Vec<u8> {
    let mut out = Vec::new();
    let mut run: Option<(BlockId, u16)> = None;
    let flush = |out: &mut Vec<u8>, r: (BlockId, u16)| {
        out.extend_from_slice(&r.1.to_le_bytes());
        out.extend_from_slice(&r.0 .0.to_le_bytes());
    };
    for (_, id) in chunk.iter() {
        run = match run {
            Some((b, n)) if b == id && n < u16::MAX => Some((b, n + 1)),
            Some(r) => {
                flush(&mut out, r);
                Some((id, 1))
            }
            None => Some((id, 1)),
        };
    }
    if let Some(r) = run {
        flush(&mut out, r);
    }
    out
}

fn striped_chunk(tag: u32) -> Chunk {
    let mut c = Chunk::filled(BlockId(0));
    for i in 0..CHUNK_VOLUME {
        let id = ((i as u32) / 16 + tag) % 5;
        c.set(LocalPos::from_index(i), BlockId(id));
    }
    c
}

#[test]
fn lru_order_and_memory_budget_are_enforced() {
    let dim: Arc<str> = Arc::from("base:main");
    let mut probe = striped_chunk(0);
    probe.condense();
    let one = estimate_entry_bytes(&dim, &probe);
    let mut cache = CleanChunkCache::new(one * 2);

    let (p0, p1, p2) = (
        ChunkPos::new(0, 0, 0),
        ChunkPos::new(1, 0, 0),
        ChunkPos::new(2, 0, 0),
    );
    assert!(cache.insert(&dim, p0, striped_chunk(0)));
    assert!(cache.insert(&dim, p1, striped_chunk(0)));
    assert!(cache.used_bytes() <= cache.budget_bytes());

    // 访问 p0 使其变为最近使用，写入 p2 时应淘汰 p1。
    assert!(cache.peek(&dim, p0).is_some());
    assert!(cache.insert(&dim, p2, striped_chunk(0)));
    assert!(cache.used_bytes() <= cache.budget_bytes());
    assert!(cache.contains(&dim, p0));
    assert!(!cache.contains(&dim, p1));
    assert!(cache.contains(&dim, p2));
    assert_eq!(cache.stats().evictions, 1);

    // 预算缩小时继续淘汰至不超上限，且单块超预算时跳过。
    cache.set_budget(one - 1);
    assert!(cache.is_empty());
    assert!(!cache.insert(&dim, p0, striped_chunk(0)));
    assert_eq!(cache.stats().skipped_oversize, 1);
    assert_eq!(cache.used_bytes(), 0);
}

#[test]
fn dimension_keys_are_isolated_and_context_changes_invalidate() {
    let main: Arc<str> = Arc::from("base:main");
    let alt: Arc<str> = Arc::from("base:other");
    let pos = ChunkPos::new(3, 1, -2);
    let mut cache = CleanChunkCache::new(1024 * 1024);
    cache.bind_context(&main, 1, 100);
    cache.bind_context(&alt, 2, 100);
    assert!(cache.insert(&main, pos, Chunk::filled(BlockId(1))));
    assert!(cache.insert(&alt, pos, Chunk::filled(BlockId(2))));

    assert_eq!(
        cache.take(&main, pos).unwrap().get(LocalPos::new(0, 0, 0)),
        BlockId(1)
    );
    assert_eq!(
        cache.take(&alt, pos).unwrap().get(LocalPos::new(0, 0, 0)),
        BlockId(2)
    );

    // 同维度换种子只清该维度。
    assert!(cache.insert(&main, pos, Chunk::filled(BlockId(1))));
    assert!(cache.insert(&alt, pos, Chunk::filled(BlockId(2))));
    cache.bind_context(&main, 99, 100);
    assert!(!cache.contains(&main, pos));
    assert!(cache.contains(&alt, pos));

    // 方块注册表指纹变化清空全部维度。
    cache.bind_context(&main, 99, 200);
    assert!(cache.is_empty());
}

#[test]
fn cached_generated_chunks_match_byte_for_byte() {
    let mut reg = Registry::new();
    let palette = Palette::register(&mut reg).unwrap();
    let w = new_world(
        7,
        palette,
        &SpawnPreset::default(),
        &GuaranteePreset::default(),
    )
    .expect("spawn");
    let dim: Arc<str> = Arc::from("base:main");
    let mut cache = CleanChunkCache::new(DEFAULT_CLEAN_CACHE_BYTES);
    let spawn_chunk =
        BlockPos::new(w.spawn.x as Coord, w.spawn.y as Coord, w.spawn.z as Coord).chunk();

    for dx in -1..=1 {
        let pos = ChunkPos::new(spawn_chunk.x + dx, spawn_chunk.y, spawn_chunk.z);
        let fresh = w.gen.generate(pos);
        let fresh_bytes = encode_rle(&fresh);
        assert!(cache.insert(&dim, pos, fresh));
        let cached = cache.take(&dim, pos).expect("cached");
        let again = w.gen.generate(pos);
        assert_eq!(encode_rle(&cached), fresh_bytes);
        assert_eq!(encode_rle(&cached), encode_rle(&again));
        for (p, id) in again.iter() {
            assert_eq!(cached.get(p), id);
        }
    }
}

struct CountingSrc {
    calls: Arc<AtomicUsize>,
    deferred: bool,
}

impl ChunkSource for CountingSrc {
    fn generate(&self, pos: ChunkPos) -> Chunk {
        self.calls.fetch_add(1, Ordering::SeqCst);
        striped_chunk((mw_coord::delta(pos.x, 0).unsigned_abs() + 1) % 7)
    }

    fn deferred(&self) -> bool {
        self.deferred
    }
}

fn test_reg() -> Registry {
    let mut reg = Registry::new();
    for i in 1..6 {
        reg.register(BlockDef::solid(&format!("base:b{i}"), i))
            .unwrap();
    }
    reg
}

fn step_until_idle(s: &mut ChunkStreamer, eye: BlockPos) {
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
    while std::time::Instant::now() < deadline {
        let _ = s.update(eye);
        if s.is_idle() {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    panic!("streamer did not become idle: {:?}", s.stats());
}

#[test]
fn streamer_reuses_clean_chunks_skips_dirty_and_bypasses_deferred() {
    let calls = Arc::new(AtomicUsize::new(0));
    let cfg = StreamConfig {
        radius_h: 1,
        radius_v: 0,
        threads: 1,
        clean_cache_bytes: 4 * 1024 * 1024,
        ..StreamConfig::default()
    };
    let mut s = ChunkStreamer::new(
        Arc::new(CountingSrc {
            calls: Arc::clone(&calls),
            deferred: false,
        }),
        Arc::new(test_reg()),
        Arc::new(FaceCullMesher),
        cfg.clone(),
    );
    let home = BlockPos::new(8, 8, 8);
    let far = BlockPos::new(8 + 20 * 16, 8, 8);
    step_until_idle(&mut s, home);
    let after_first = calls.load(Ordering::SeqCst);
    assert!(after_first > 0);

    // 修改一个区块后离开：修改块进 evicted，不进干净缓存；其余干净块进缓存。
    let dirty_pos = BlockPos::new(8, 8, 8);
    s.world_mut().set_block(dirty_pos, BlockId(4));
    let mut evicted = Vec::new();
    for _ in 0..400 {
        evicted.extend(s.update(far).evicted);
        if s.is_idle() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    assert!(evicted.iter().any(|(p, _)| *p == home.chunk()));
    let after_far = calls.load(Ordering::SeqCst);

    // 折返回来：干净块命中缓存不再重新生成，仅有被修改卸载的块重新请求。
    step_until_idle(&mut s, home);
    let regen = calls.load(Ordering::SeqCst) - after_far;
    assert_eq!(regen, 1, "仅脏块需要重新请求，干净块应全部命中缓存");
    assert!(s.clean_cache_stats().hits >= after_first as u64 - 1);

    // 远端延迟来源绝不读/写干净缓存。
    let remote_calls = Arc::new(AtomicUsize::new(0));
    let mut remote = ChunkStreamer::new(
        Arc::new(CountingSrc {
            calls: Arc::clone(&remote_calls),
            deferred: true,
        }),
        Arc::new(test_reg()),
        Arc::new(FaceCullMesher),
        cfg,
    );
    step_until_idle(&mut remote, home);
    step_until_idle(&mut remote, far);
    assert_eq!(remote.clean_cache_stats().inserts, 0);
    assert_eq!(remote.clean_cache_stats().hits, 0);
    assert_eq!(remote.clean_cache_stats().misses, 0);
}

#[test]
fn revoke_and_registry_change_invalidate_clean_cache() {
    let calls = Arc::new(AtomicUsize::new(0));
    let cfg = StreamConfig {
        radius_h: 1,
        radius_v: 0,
        threads: 1,
        clean_cache_bytes: 4 * 1024 * 1024,
        ..StreamConfig::default()
    };
    let mut s = ChunkStreamer::new(
        Arc::new(CountingSrc {
            calls: Arc::clone(&calls),
            deferred: false,
        }),
        Arc::new(test_reg()),
        Arc::new(FaceCullMesher),
        cfg,
    );
    let home = BlockPos::new(8, 8, 8);
    let far = BlockPos::new(8 + 20 * 16, 8, 8);
    step_until_idle(&mut s, home);
    s.revoke(home.chunk());
    assert_eq!(s.clean_cache_stats().inserts, 0);

    step_until_idle(&mut s, far);
    assert!(s.clean_cache_stats().entries > 0);
    let mut reg2 = test_reg();
    reg2.register(BlockDef::solid("base:extra", 6)).unwrap();
    s.sync_clean_cache_registry(&reg2);
    assert_eq!(s.clean_cache_stats().entries, 0);
}
