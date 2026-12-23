//! 干净区块缓存的键、统计、平台预算常量、注册表指纹与共享句柄。

use super::CleanChunkCache;
use mw_world::{BlockId, BlockRegistry, Chunk, ChunkPos};
use std::sync::{Arc, Mutex};

/// 桌面端默认干净区块缓存内存预算（64 MiB）。
pub const DEFAULT_CLEAN_CACHE_BYTES: usize = 64 * 1024 * 1024;
/// 手机端默认干净区块缓存内存预算（16 MiB）。
pub const MOBILE_CLEAN_CACHE_BYTES: usize = 16 * 1024 * 1024;

/// 条目索引与容器节点的保守估算开销（字节）。
const ENTRY_OVERHEAD_BYTES: usize = 128;

/// 当前运行平台的默认干净区块缓存内存预算。
pub fn default_clean_cache_bytes() -> usize {
    if cfg!(target_os = "android") {
        MOBILE_CLEAN_CACHE_BYTES
    } else {
        DEFAULT_CLEAN_CACHE_BYTES
    }
}

/// 干净区块缓存键：维度标识 + 区块坐标。
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct CleanCacheKey {
    /// 维度标识。
    pub dim: Arc<str>,
    /// 区块坐标。
    pub pos: ChunkPos,
}

/// 干净区块缓存运行统计。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CleanCacheStats {
    /// 查询命中次数。
    pub hits: u64,
    /// 查询未命中次数。
    pub misses: u64,
    /// 成功写入缓存的次数。
    pub inserts: u64,
    /// 因内存预算淘汰的次数。
    pub evictions: u64,
    /// 因单块超过预算而跳过缓存的次数。
    pub skipped_oversize: u64,
    /// 当前缓存条目数。
    pub entries: usize,
    /// 当前估算占用字节数。
    pub used_bytes: usize,
    /// 当前预算上限字节数。
    pub budget_bytes: usize,
}

/// 估算单个缓存条目的总内存占用（字节）。
pub(super) fn estimate_entry_bytes(dim: &str, chunk: &Chunk) -> usize {
    chunk
        .heap_bytes()
        .saturating_add(std::mem::size_of::<Chunk>())
        .saturating_add(dim.len())
        .saturating_add(ENTRY_OVERHEAD_BYTES)
}

/// 计算方块注册表的确定性指纹（FNV-1a，覆盖编号与名称）。
pub fn registry_fingerprint(registry: &dyn BlockRegistry) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let feed = |h: &mut u64, bytes: &[u8]| {
        for &b in bytes {
            *h ^= u64::from(b);
            *h = h.wrapping_mul(0x0100_0000_01b3);
        }
    };
    feed(&mut hash, &(registry.len() as u64).to_le_bytes());
    for i in 0..registry.len() {
        let id = i as u32;
        feed(&mut hash, &id.to_le_bytes());
        if let Some(def) = registry.def(BlockId(id)) {
            feed(&mut hash, def.name.as_bytes());
            feed(&mut hash, &[0]);
        }
    }
    hash
}

/// 可在同世界多维度间共享同一内存预算的干净区块缓存句柄。
#[derive(Clone, Debug)]
pub struct SharedCleanCache(Arc<Mutex<CleanChunkCache>>);

impl SharedCleanCache {
    /// 创建共享缓存实例。
    pub fn new(budget_bytes: usize) -> Self {
        Self(Arc::new(Mutex::new(CleanChunkCache::new(budget_bytes))))
    }

    /// 在互斥锁保护下访问底层缓存。
    pub fn with<R>(&self, f: impl FnOnce(&mut CleanChunkCache) -> R) -> R {
        let mut guard = self.0.lock().unwrap_or_else(|e| e.into_inner());
        f(&mut guard)
    }

    /// 清空全部缓存条目与上下文记录。
    pub fn clear(&self) {
        self.with(CleanChunkCache::clear);
    }

    /// 读取统计快照。
    pub fn stats(&self) -> CleanCacheStats {
        self.with(|c| c.stats())
    }
}
