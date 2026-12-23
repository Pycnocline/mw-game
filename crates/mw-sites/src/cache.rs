//! 双代有界缓存 `SiteCache`（复用 `mw-worldgen/src/columns.rs` 换代模式）。
//!
//! 缓存纯度不变量：任意清空或驱逐均不得改变任何区块的最终生成结果。

use crate::ir::CompiledSite;
use crate::roads::ConnectorPlan;
use crate::sieve::PlannedSite;
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, PoisonError};

/// `MacroCache` 每代上限（双代峰值 ≤ 512 个区域）。
pub const MACRO_PER_GEN: usize = 256;
/// `CompiledCache` 每代上限（双代峰值 ≤ 128 个站点）。
pub const COMPILED_PER_GEN: usize = 64;
/// 宏观规划缓存区域边长（格），即 `16×16` 个水平区块列。
pub const REGION_SIZE: i64 = 256;

/// 新旧两代泛型容器：当代满额时整代轮换，旧代仍被引用的条目自动迁回当代。
struct Generations<K, V> {
    now: BTreeMap<K, Arc<V>>,
    old: BTreeMap<K, Arc<V>>,
}

impl<K: Ord, V> Default for Generations<K, V> {
    fn default() -> Self {
        Self {
            now: BTreeMap::new(),
            old: BTreeMap::new(),
        }
    }
}

impl<K: Ord + Copy, V> Generations<K, V> {
    fn get_or_insert(&mut self, cap: usize, key: K, build: impl FnOnce() -> V) -> Arc<V> {
        if let Some(hit) = self.now.get(&key) {
            return Arc::clone(hit);
        }
        if let Some(promoted) = self.old.remove(&key) {
            if self.now.len() >= cap {
                self.old = std::mem::take(&mut self.now);
            }
            self.now.insert(key, Arc::clone(&promoted));
            return promoted;
        }
        // 在持有锁外构建通常更佳，但宏观/编译单次耗时有界且无重入；
        // 先检查容量再插入以保证双代总量严格受控。
        let val = Arc::new(build());
        if self.now.len() >= cap {
            self.old = std::mem::take(&mut self.now);
        }
        self.now.insert(key, Arc::clone(&val));
        val
    }

    fn clear(&mut self) {
        self.now.clear();
        self.old.clear();
    }

    fn len(&self) -> usize {
        self.now.len() + self.old.len()
    }
}

/// 单个宏观规划区域的缓存内容。
#[derive(Clone, Debug)]
pub struct RegionPlan {
    /// 实际包围盒与该区域相交的全部存活站点，严格按 `rank` 升序。
    pub sites: Vec<PlannedSite>,
}

/// 线程安全、双代有界的站点生成缓存。
#[derive(Default)]
pub struct SiteCache {
    macro_cache: Mutex<Generations<(i64, i64, i64), RegionPlan>>,
    road_cache: Mutex<Generations<(i64, i64, i64), Vec<ConnectorPlan>>>,
    compiled_cache: Mutex<Generations<(i64, u64), CompiledSite>>,
}

impl SiteCache {
    /// 创建空缓存。
    pub fn new() -> Self {
        Self::default()
    }

    /// 获取或构建 `(seed, rx, rz)` 对应的宏观区域规划。
    pub fn region(
        &self,
        seed: i64,
        rx: i64,
        rz: i64,
        build: impl FnOnce() -> RegionPlan,
    ) -> Arc<RegionPlan> {
        let mut guard = self
            .macro_cache
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        guard.get_or_insert(MACRO_PER_GEN, (seed, rx, rz), build)
    }

    /// 获取或构建 `(seed, site_id)` 对应的已编译站点蓝图。
    pub fn compiled(
        &self,
        seed: i64,
        site_id: u64,
        build: impl FnOnce() -> CompiledSite,
    ) -> Arc<CompiledSite> {
        let mut guard = self
            .compiled_cache
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        guard.get_or_insert(COMPILED_PER_GEN, (seed, site_id), build)
    }

    /// 获取或构建 `(seed, rx, rz)` 对应的宏观区域路网规划。
    pub fn roads(
        &self,
        seed: i64,
        rx: i64,
        rz: i64,
        build: impl FnOnce() -> Vec<ConnectorPlan>,
    ) -> Arc<Vec<ConnectorPlan>> {
        let mut guard = self
            .road_cache
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        guard.get_or_insert(MACRO_PER_GEN, (seed, rx, rz), build)
    }

    /// 清空宏规划与编译蓝图两层缓存。
    pub fn clear(&self) {
        self.macro_cache
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clear();
        self.road_cache
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clear();
        self.compiled_cache
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clear();
    }

    /// 当前宏缓存条目总数（当代 + 旧代，不超过 `2 * MACRO_PER_GEN`）。
    pub fn macro_len(&self) -> usize {
        self.macro_cache
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .len()
    }

    /// 当前编译缓存条目总数（当代 + 旧代，不超过 `2 * COMPILED_PER_GEN`）。
    pub fn compiled_len(&self) -> usize {
        self.compiled_cache
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .len()
    }
}
