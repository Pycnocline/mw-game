//! 单机干净区块最近最少使用（LRU）缓存。
//!
//! 只存放未修改且未留存的干净区块，键为 `(维度标识, ChunkPos)`，按估算堆内存字节数执行
//! 预算上限淘汰。仅作为无副作用的纯加速层：内容与重新生成逐字节一致，不依赖墙钟，
//! 不引入存档、玩法或图形依赖。

mod slot;
#[cfg(test)]
mod tests;
mod types;

pub(crate) use slot::CacheSlot;
pub use types::{
    default_clean_cache_bytes, registry_fingerprint, CleanCacheKey, CleanCacheStats,
    SharedCleanCache, DEFAULT_CLEAN_CACHE_BYTES, MOBILE_CLEAN_CACHE_BYTES,
};

use mw_world::{Chunk, ChunkPos};
use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;
use types::estimate_entry_bytes;

struct CacheEntry {
    chunk: Chunk,
    bytes: usize,
    seq: u64,
}

/// 按内存预算淘汰的干净区块 LRU 缓存。
pub struct CleanChunkCache {
    budget_bytes: usize,
    used_bytes: usize,
    next_seq: u64,
    entries: HashMap<CleanCacheKey, CacheEntry>,
    order: BTreeMap<u64, CleanCacheKey>,
    dim_seeds: HashMap<Arc<str>, i64>,
    registry_hash: Option<u64>,
    hits: u64,
    misses: u64,
    inserts: u64,
    evictions: u64,
    skipped_oversize: u64,
}

impl std::fmt::Debug for CleanChunkCache {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CleanChunkCache")
            .field("entries", &self.entries.len())
            .field("used_bytes", &self.used_bytes)
            .field("budget_bytes", &self.budget_bytes)
            .field("hits", &self.hits)
            .field("misses", &self.misses)
            .field("evictions", &self.evictions)
            .finish()
    }
}

impl CleanChunkCache {
    /// 创建指定字节预算的空缓存；预算为 0 表示禁用缓存。
    pub fn new(budget_bytes: usize) -> Self {
        Self {
            budget_bytes,
            used_bytes: 0,
            next_seq: 0,
            entries: HashMap::new(),
            order: BTreeMap::new(),
            dim_seeds: HashMap::new(),
            registry_hash: None,
            hits: 0,
            misses: 0,
            inserts: 0,
            evictions: 0,
            skipped_oversize: 0,
        }
    }

    /// 当前预算上限（字节）。
    pub fn budget_bytes(&self) -> usize {
        self.budget_bytes
    }

    /// 当前估算占用（字节）。
    pub fn used_bytes(&self) -> usize {
        self.used_bytes
    }

    /// 当前条目数。
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// 缓存是否为空。
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// 当前统计快照。
    pub fn stats(&self) -> CleanCacheStats {
        CleanCacheStats {
            hits: self.hits,
            misses: self.misses,
            inserts: self.inserts,
            evictions: self.evictions,
            skipped_oversize: self.skipped_oversize,
            entries: self.entries.len(),
            used_bytes: self.used_bytes,
            budget_bytes: self.budget_bytes,
        }
    }

    /// 调整内存预算；若超出新预算则按最久未使用顺序淘汰。
    pub fn set_budget(&mut self, budget_bytes: usize) {
        self.budget_bytes = budget_bytes;
        if budget_bytes == 0 {
            self.clear_entries();
            return;
        }
        self.evict_to_fit(0);
    }

    /// 清空全部缓存条目与已绑定的上下文记录。
    pub fn clear(&mut self) {
        self.clear_entries();
        self.dim_seeds.clear();
        self.registry_hash = None;
    }

    /// 仅清空指定维度的缓存条目。
    pub fn clear_dim(&mut self, dim: &str) {
        let stale: Vec<CleanCacheKey> = self
            .entries
            .keys()
            .filter(|k| k.dim.as_ref() == dim)
            .cloned()
            .collect();
        for key in stale {
            self.remove_key(&key);
        }
        self.dim_seeds.remove(dim);
    }

    /// 绑定当前维度、种子与方块注册表指纹；任一项变更时自动失效旧条目。
    pub fn bind_context(&mut self, dim: &Arc<str>, seed: i64, registry_hash: u64) {
        if let Some(prev) = self.registry_hash {
            if prev != registry_hash {
                self.clear();
            }
        }
        self.registry_hash = Some(registry_hash);
        if let Some(&prev_seed) = self.dim_seeds.get(dim) {
            if prev_seed != seed {
                self.clear_dim(dim);
            }
        }
        self.dim_seeds.insert(Arc::clone(dim), seed);
    }

    /// 将干净区块收拢后写入缓存；超过预算时淘汰最久未使用条目，单块超预算则跳过。
    pub fn insert(&mut self, dim: &Arc<str>, pos: ChunkPos, mut chunk: Chunk) -> bool {
        let key = CleanCacheKey {
            dim: Arc::clone(dim),
            pos,
        };
        if self.budget_bytes == 0 {
            self.remove_key(&key);
            return false;
        }
        chunk.condense();
        let bytes = estimate_entry_bytes(dim, &chunk);
        if bytes > self.budget_bytes {
            self.remove_key(&key);
            self.skipped_oversize = self.skipped_oversize.saturating_add(1);
            return false;
        }
        self.remove_key(&key);
        self.evict_to_fit(bytes);
        let seq = self.next_seq();
        self.order.insert(seq, key.clone());
        self.entries.insert(key, CacheEntry { chunk, bytes, seq });
        self.used_bytes = self.used_bytes.saturating_add(bytes);
        self.inserts = self.inserts.saturating_add(1);
        true
    }

    /// 取出并移除缓存中的区块，同时更新命中统计。
    pub fn take(&mut self, dim: &str, pos: ChunkPos) -> Option<Chunk> {
        let key = CleanCacheKey {
            dim: Arc::from(dim),
            pos,
        };
        match self.remove_key(&key) {
            Some(chunk) => {
                self.hits = self.hits.saturating_add(1);
                Some(chunk)
            }
            None => {
                self.misses = self.misses.saturating_add(1);
                None
            }
        }
    }

    /// 只读查看缓存中的区块并刷新最近使用顺序；不移出缓存。
    pub fn peek(&mut self, dim: &str, pos: ChunkPos) -> Option<&Chunk> {
        let key = CleanCacheKey {
            dim: Arc::from(dim),
            pos,
        };
        let seq = self.next_seq();
        let entry = self.entries.get_mut(&key)?;
        self.order.remove(&entry.seq);
        entry.seq = seq;
        self.order.insert(seq, key);
        self.hits = self.hits.saturating_add(1);
        Some(&entry.chunk)
    }

    /// 移除指定键，不计入未命中统计。
    pub fn remove(&mut self, dim: &str, pos: ChunkPos) -> bool {
        let key = CleanCacheKey {
            dim: Arc::from(dim),
            pos,
        };
        self.remove_key(&key).is_some()
    }

    /// 查询缓存中是否存在指定键（不影响 LRU 顺序）。
    pub fn contains(&self, dim: &str, pos: ChunkPos) -> bool {
        let key = CleanCacheKey {
            dim: Arc::from(dim),
            pos,
        };
        self.entries.contains_key(&key)
    }

    fn next_seq(&mut self) -> u64 {
        let seq = self.next_seq;
        self.next_seq = self.next_seq.wrapping_add(1);
        seq
    }

    fn clear_entries(&mut self) {
        self.entries.clear();
        self.order.clear();
        self.used_bytes = 0;
    }

    fn remove_key(&mut self, key: &CleanCacheKey) -> Option<Chunk> {
        let entry = self.entries.remove(key)?;
        self.order.remove(&entry.seq);
        self.used_bytes = self.used_bytes.saturating_sub(entry.bytes);
        Some(entry.chunk)
    }

    fn evict_to_fit(&mut self, incoming_bytes: usize) {
        while self.used_bytes.saturating_add(incoming_bytes) > self.budget_bytes {
            let Some((_, oldest)) = self.order.pop_first() else {
                break;
            };
            if let Some(entry) = self.entries.remove(&oldest) {
                self.used_bytes = self.used_bytes.saturating_sub(entry.bytes);
                self.evictions = self.evictions.saturating_add(1);
            }
        }
    }
}
