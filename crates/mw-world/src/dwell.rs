//! 玩家停留留存规则：纯游戏时间累计，无墙钟、无 IO、无外部依赖。
//!
//! 玩家所在区块及其水平、垂直各 1 区块内（3×3×3）累计整数毫秒游戏时间，
//! 达到阈值后标记为留存；同一游戏时间增量内多名玩家覆盖同一区块只计一次。
//! 未达阈值的计时表仅驻留会话内存，超出上限按最近最少使用顺序淘汰。

use crate::coords::ChunkPos;
use crate::world::World;
use mw_coord::coord;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::sync::Arc;

/// 默认停留留存阈值（毫秒）：120 秒游戏时间。
pub const DEFAULT_DWELL_MS: u64 = 120_000;

/// 未达阈值的会话内存计时表默认容量上限。
pub const DWELL_MAX_ENTRIES: usize = 8_192;

/// 停留计时的区块邻域半径（水平与垂直各 1 区块，构成 3×3×3）。
pub const DWELL_RADIUS: i32 = 1;

/// 世界元数据 `records` 中保存单机停留阈值的键名。
pub const RECORD_KEY: &str = "dwell.retain_ms";

type DwellKey = (Arc<str>, ChunkPos);

#[derive(Clone, Copy, Debug)]
struct PendingEntry {
    elapsed_ms: u64,
    seq: u64,
}

/// 按维度与区块坐标累计玩家停留游戏时间并判定留存。
///
/// 阈值为 `0` 时禁用留存判定。未达阈值条目按最近最少使用顺序淘汰，上限为 [`Self::max_entries`]。
#[derive(Clone, Debug)]
pub struct DwellTracker {
    threshold_ms: u64,
    max_entries: usize,
    next_seq: u64,
    pending: HashMap<DwellKey, PendingEntry>,
    lru: BTreeMap<u64, DwellKey>,
    retained: HashSet<DwellKey>,
    dims: HashMap<String, Arc<str>>,
}

impl Default for DwellTracker {
    fn default() -> Self {
        Self::new(DEFAULT_DWELL_MS)
    }
}

impl DwellTracker {
    /// 使用指定阈值（毫秒）与默认容量上限 [`DWELL_MAX_ENTRIES`] 创建计时器。
    pub fn new(threshold_ms: u64) -> Self {
        Self::with_max_entries(threshold_ms, DWELL_MAX_ENTRIES)
    }

    /// 使用指定阈值（毫秒）与未达阈值计时表容量上限创建计时器。
    pub fn with_max_entries(threshold_ms: u64, max_entries: usize) -> Self {
        Self {
            threshold_ms,
            max_entries,
            next_seq: 0,
            pending: HashMap::new(),
            lru: BTreeMap::new(),
            retained: HashSet::new(),
            dims: HashMap::new(),
        }
    }

    /// 当前留存阈值（毫秒）。`0` 表示禁用。
    pub fn threshold_ms(&self) -> u64 {
        self.threshold_ms
    }

    /// 更新留存阈值（毫秒）。`0` 表示禁用。
    pub fn set_threshold_ms(&mut self, threshold_ms: u64) {
        self.threshold_ms = threshold_ms;
    }

    /// 未达阈值计时表的容量上限。
    pub fn max_entries(&self) -> usize {
        self.max_entries
    }

    /// 当前未达阈值计时表中的条目数。
    pub fn pending_len(&self) -> usize {
        self.pending.len()
    }

    /// 当前会话已标记为留存的区块数。
    pub fn retained_len(&self) -> usize {
        self.retained.len()
    }

    /// 查询某区块当前未达阈值的累计停留毫秒数；未跟踪、已淘汰或已留存时返回 `None`。
    pub fn pending_ms(&self, dim: &str, pos: ChunkPos) -> Option<u64> {
        let dim_key = self.dims.get(dim)?;
        self.pending
            .get(&(Arc::clone(dim_key), pos))
            .map(|e| e.elapsed_ms)
    }

    /// 查询某区块在本会话中是否已被标记为留存。
    pub fn is_retained(&self, dim: &str, pos: ChunkPos) -> bool {
        let Some(dim_key) = self.dims.get(dim) else {
            return false;
        };
        self.retained.contains(&(Arc::clone(dim_key), pos))
    }

    /// 清空全部计时与留存记录（切换世界时调用）。
    pub fn clear(&mut self) {
        self.next_seq = 0;
        self.pending.clear();
        self.lru.clear();
        self.retained.clear();
        self.dims.clear();
    }

    /// 推进指定维度上的一步游戏时间增量（毫秒），所有覆盖区块均视为已加载。
    /// 返回本次新标记为留存的区块坐标（升序）。
    pub fn advance(&mut self, dim: &str, centers: &[ChunkPos], dt_ms: u64) -> Vec<ChunkPos> {
        self.advance_loaded(dim, centers, dt_ms, |_| true)
    }

    /// 推进指定维度上的一步游戏时间增量（毫秒），仅当 `is_loaded(pos)` 为真时将达标区块晋升为留存。
    /// 同一增量内多名玩家覆盖同一区块只累加一次；`dt_ms == 0` 或阈值为 `0` 时不做任何改变。
    /// 返回本次新标记为留存的区块坐标（升序）。
    pub fn advance_loaded(
        &mut self,
        dim: &str,
        centers: &[ChunkPos],
        dt_ms: u64,
        mut is_loaded: impl FnMut(ChunkPos) -> bool,
    ) -> Vec<ChunkPos> {
        if dt_ms == 0 || self.threshold_ms == 0 || self.max_entries == 0 || centers.is_empty() {
            return Vec::new();
        }
        let mut covered = BTreeSet::new();
        for &c in centers {
            for dy in -coord(DWELL_RADIUS)..=coord(DWELL_RADIUS) {
                let Some(y) = c.y.checked_add(dy) else {
                    continue;
                };
                for dz in -coord(DWELL_RADIUS)..=coord(DWELL_RADIUS) {
                    let Some(z) = c.z.checked_add(dz) else {
                        continue;
                    };
                    for dx in -coord(DWELL_RADIUS)..=coord(DWELL_RADIUS) {
                        let Some(x) = c.x.checked_add(dx) else {
                            continue;
                        };
                        covered.insert(ChunkPos::new(x, y, z));
                    }
                }
            }
        }
        let dim_key = self.intern_dim(dim);
        let mut newly = Vec::new();
        for pos in covered {
            let key = (Arc::clone(&dim_key), pos);
            if self.retained.contains(&key) {
                continue;
            }
            let seq = self.next_seq;
            self.next_seq = self.next_seq.wrapping_add(1);
            let elapsed_ms = if let Some(entry) = self.pending.get_mut(&key) {
                self.lru.remove(&entry.seq);
                entry.elapsed_ms = entry.elapsed_ms.saturating_add(dt_ms);
                entry.seq = seq;
                entry.elapsed_ms
            } else {
                self.pending.insert(
                    key.clone(),
                    PendingEntry {
                        elapsed_ms: dt_ms,
                        seq,
                    },
                );
                dt_ms
            };
            if elapsed_ms >= self.threshold_ms && is_loaded(pos) {
                self.pending.remove(&key);
                self.retained.insert(key);
                newly.push(pos);
            } else {
                self.lru.insert(seq, key);
            }
        }
        while self.pending.len() > self.max_entries {
            let Some((_, old_key)) = self.lru.pop_first() else {
                break;
            };
            self.pending.remove(&old_key);
        }
        newly
    }

    fn intern_dim(&mut self, dim: &str) -> Arc<str> {
        if let Some(existing) = self.dims.get(dim) {
            return Arc::clone(existing);
        }
        let arc: Arc<str> = Arc::from(dim);
        self.dims.insert(dim.to_owned(), Arc::clone(&arc));
        arc
    }
}

/// 从元数据记录文本解码停留留存阈值（毫秒）。无法解析时返回 `None`。
pub fn decode_threshold_ms(raw: &str) -> Option<u64> {
    raw.trim().parse::<u64>().ok()
}

/// 将停留留存阈值编码为元数据记录文本；等于默认值 [`DEFAULT_DWELL_MS`] 时返回 `None` 以保持旧存档字节不变。
pub fn encode_threshold_ms(ms: u64) -> Option<String> {
    (ms != DEFAULT_DWELL_MS).then(|| ms.to_string())
}

impl World {
    /// 标记已加载区块需要写入存档，不触发网格重建、光照重算或方块变更事件。
    /// 区块未加载时返回 `false`，已加载时纳入待落盘集合并返回 `true`。
    pub fn mark_modified(&mut self, pos: ChunkPos) -> bool {
        if !self.chunks.contains_key(&pos) {
            return false;
        }
        self.modified.insert(pos);
        true
    }
}
