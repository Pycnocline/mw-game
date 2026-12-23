//! `ChunkStreamer` 上的干净区块缓存槽位与对外控制方法。

use super::{registry_fingerprint, CleanCacheStats, SharedCleanCache};
use crate::ChunkStreamer;
use mw_world::{BlockRegistry, Chunk, ChunkPos};
use std::sync::Arc;

/// 单个 `ChunkStreamer` 持有的缓存槽位，固定绑定该流的维度键。
pub(crate) struct CacheSlot {
    dim: Arc<str>,
    seed: Option<i64>,
    registry_hash: u64,
    cache: SharedCleanCache,
}

impl CacheSlot {
    pub(crate) fn new(budget_bytes: usize, registry: &dyn BlockRegistry) -> Self {
        let dim: Arc<str> = Arc::from("");
        let registry_hash = registry_fingerprint(registry);
        let cache = SharedCleanCache::new(budget_bytes);
        cache.with(|c| c.registry_hash = Some(registry_hash));
        Self {
            dim,
            seed: None,
            registry_hash,
            cache,
        }
    }

    pub(crate) fn insert(&self, pos: ChunkPos, chunk: Chunk) -> bool {
        self.cache.with(|c| c.insert(&self.dim, pos, chunk))
    }

    pub(crate) fn take(&self, pos: ChunkPos) -> Option<Chunk> {
        self.cache.with(|c| c.take(&self.dim, pos))
    }

    pub(crate) fn remove(&self, pos: ChunkPos) -> bool {
        self.cache.with(|c| c.remove(&self.dim, pos))
    }

    pub(crate) fn bind(&mut self, dim: Arc<str>, seed: i64, cache: SharedCleanCache) {
        cache.with(|c| c.bind_context(&dim, seed, self.registry_hash));
        self.dim = dim;
        self.seed = Some(seed);
        self.cache = cache;
    }

    pub(crate) fn set_dim(&mut self, dim: Arc<str>, seed: i64) {
        self.cache
            .with(|c| c.bind_context(&dim, seed, self.registry_hash));
        self.dim = dim;
        self.seed = Some(seed);
    }

    pub(crate) fn set_registry_hash(&mut self, registry_hash: u64) {
        if self.registry_hash != registry_hash {
            self.registry_hash = registry_hash;
            self.cache.clear();
            let dim = Arc::clone(&self.dim);
            let seed = self.seed;
            self.cache.with(|c| {
                c.registry_hash = Some(registry_hash);
                if let Some(s) = seed {
                    c.dim_seeds.insert(dim, s);
                }
            });
        }
    }

    pub(crate) fn set_budget(&self, bytes: usize) {
        self.cache.with(|c| c.set_budget(bytes));
    }

    pub(crate) fn clear(&self) {
        self.cache.clear();
    }

    pub(crate) fn stats(&self) -> CleanCacheStats {
        self.cache.stats()
    }
}

impl ChunkStreamer {
    /// 绑定共享干净区块缓存及当前维度与种子；注册表或种子变化时自动清空对应旧条目。
    pub fn bind_clean_cache(
        &mut self,
        dim: impl Into<Arc<str>>,
        seed: i64,
        cache: &SharedCleanCache,
    ) {
        self.clean_cache.bind(dim.into(), seed, cache.clone());
    }

    /// 设置当前流在干净区块缓存中的维度标识与种子；种子变更时清空该维度旧条目。
    pub fn set_clean_cache_dim(&mut self, dim: impl Into<Arc<str>>, seed: i64) {
        self.clean_cache.set_dim(dim.into(), seed);
    }

    /// 调整干净区块缓存预算（字节）；设为 `0` 表示关闭并清空缓存。
    pub fn set_clean_cache_budget(&mut self, bytes: usize) {
        self.clean_cache.set_budget(bytes);
    }

    /// 更换或校验方块登记表指纹；变化时清空缓存防止编号错位。
    pub fn sync_clean_cache_registry(&mut self, registry: &dyn BlockRegistry) {
        self.clean_cache
            .set_registry_hash(registry_fingerprint(registry));
    }

    /// 清空全部干净区块缓存（切换世界、维度定义或种子时调用）。
    pub fn clear_clean_cache(&mut self) {
        self.clean_cache.clear();
    }

    /// 使指定区块在干净区块缓存中的条目失效。
    pub fn invalidate_clean_cache(&mut self, pos: ChunkPos) {
        self.clean_cache.remove(pos);
    }

    /// 读取干净区块缓存统计信息。
    pub fn clean_cache_stats(&self) -> CleanCacheStats {
        self.clean_cache.stats()
    }
}
