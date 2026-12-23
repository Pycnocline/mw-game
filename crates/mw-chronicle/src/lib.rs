//! 基地变更年表。调用方提供已按领地过滤的变更和快照索引。
//! 查询只返回保留的分钟末次写入，不保留同一分钟内的位置中间态。
#![forbid(unsafe_code)]
#![allow(missing_docs)] // 待补文档，补完改为 warn，见 Issue 556
mod codec;
use mw_coord::Coord;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const DEFAULT_MAX_CHANGES: usize = 200_000;
pub const DEFAULT_RETENTION_MS: u64 = 2_592_000_000;
const MINUTE: u64 = 60_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Change {
    pub at_ms: u64,
    pub base: u32,
    pub x: Coord,
    pub y: Coord,
    pub z: Coord,
    pub block: u32,
}
impl Change {
    fn pos(self) -> Position {
        (self.x, self.y, self.z)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Snapshot {
    pub at_ms: u64,
    pub base: u32,
    pub id: u64,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChronError {
    TimeWentBack,
    Corrupt,
    Version,
}

type Position = (Coord, Coord, Coord);
type Stamp = (u64, u64);

#[derive(Clone, Debug, Default)]
struct History {
    // 即使所有变更都已清理，仍保留最近一次写入的时间以判断回退。
    last_ms: Option<u64>,
    changes: BTreeMap<Stamp, Change>,
    current_minute: BTreeMap<Position, Stamp>,
    snapshots: BTreeMap<u64, Snapshot>,
    anchor_limit: u64,
}

impl History {
    fn insert(&mut self, c: Change) -> Result<(), ChronError> {
        if self.last_ms.is_some_and(|last| c.at_ms < last) {
            return Err(ChronError::TimeWentBack);
        }
        let order = match self.changes.last_key_value() {
            Some((&(at, n), _)) if at == c.at_ms => n.checked_add(1).ok_or(ChronError::Corrupt)?,
            _ => 0,
        };
        if self.last_ms.is_some_and(|t| t / MINUTE != c.at_ms / MINUTE) {
            self.current_minute.clear();
        }
        let stamp = (c.at_ms, order);
        if let Some(prev) = self.current_minute.insert(c.pos(), stamp) {
            self.changes.remove(&prev);
        }
        self.last_ms = Some(c.at_ms);
        self.changes.insert(stamp, c);
        Ok(())
    }

    fn pop_oldest(&mut self) {
        if let Some((stamp, c)) = self.changes.pop_first() {
            if self.current_minute.get(&c.pos()) == Some(&stamp) {
                self.current_minute.remove(&c.pos());
            }
        }
    }

    // 同时适用于快照晚于变更批量导入的情形。
    fn compact_snapshots(&mut self, limit: u64) {
        self.anchor_limit = self.anchor_limit.max(limit);
        if let Some((&anchor, _)) = self.snapshots.range(..=self.anchor_limit).next_back() {
            while self
                .snapshots
                .first_key_value()
                .is_some_and(|(&t, _)| t < anchor)
            {
                self.snapshots.pop_first();
            }
        }
    }
}

#[derive(Clone, Debug)]
pub struct Chronicle {
    max_changes_per_base: usize,
    bases: BTreeMap<u32, History>,
}
impl Default for Chronicle {
    fn default() -> Self {
        Self::new(DEFAULT_MAX_CHANGES)
    }
}

impl Chronicle {
    pub fn new(max_changes_per_base: usize) -> Self {
        Self {
            max_changes_per_base,
            bases: BTreeMap::new(),
        }
    }
    pub fn len(&self, base: u32) -> usize {
        self.bases.get(&base).map_or(0, |h| h.changes.len())
    }
    /// 最新变更在前。仅访问要展示的条目，避免网页摘要复制整份年表。
    pub fn recent(&self, base: u32, limit: usize) -> Vec<Change> {
        self.bases.get(&base).map_or_else(Vec::new, |h| {
            h.changes.values().rev().take(limit).copied().collect()
        })
    }
    pub fn record(&mut self, c: Change) -> Result<(), ChronError> {
        let h = self.bases.entry(c.base).or_default();
        h.insert(c)?;
        if h.changes.len() > self.max_changes_per_base {
            h.pop_oldest();
            let oldest = h
                .changes
                .first_key_value()
                .map_or(c.at_ms, |(&(at, _), _)| at);
            h.compact_snapshots(oldest);
        }
        Ok(())
    }

    /// 快照与变更各有独立时间顺序。同一时刻更新快照标识时以最后一次为准。
    pub fn add_snapshot(&mut self, s: Snapshot) -> Result<(), ChronError> {
        let h = self.bases.entry(s.base).or_default();
        if h.snapshots
            .last_key_value()
            .is_some_and(|(&at, _)| at > s.at_ms)
        {
            return Err(ChronError::TimeWentBack);
        }
        h.snapshots.insert(s.at_ms, s);
        if s.at_ms <= h.anchor_limit {
            h.compact_snapshots(h.anchor_limit);
        }
        Ok(())
    }

    pub fn query(&self, base: u32, from_ms: u64, to_ms: u64) -> Vec<Change> {
        let Some(h) = self.bases.get(&base).filter(|_| from_ms <= to_ms) else {
            return vec![];
        };
        h.changes
            .range((from_ms, 0)..=(to_ms, u64::MAX))
            .map(|(_, c)| *c)
            .collect()
    }

    /// 起点快照已包含该时刻的写入。只回放起点之后尚未被清理的变更。
    pub fn rebuild_plan(&self, base: u32, at_ms: u64) -> Option<(Snapshot, Vec<Change>)> {
        let h = self.bases.get(&base)?;
        let (_, s) = h.snapshots.range(..=at_ms).next_back()?;
        let changes = if s.at_ms == at_ms {
            vec![]
        } else {
            self.query(base, s.at_ms + 1, at_ms)
        };
        Some((*s, changes))
    }

    pub fn prune(&mut self, now_ms: u64, retention_ms: u64) {
        let cutoff = now_ms.saturating_sub(retention_ms);
        for h in self.bases.values_mut() {
            while h
                .changes
                .first_key_value()
                .is_some_and(|(&(t, _), _)| t < cutoff)
            {
                h.pop_oldest();
            }
            h.compact_snapshots(cutoff);
        }
    }
}
