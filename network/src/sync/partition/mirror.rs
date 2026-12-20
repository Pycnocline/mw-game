//! 客户端合并规则。

use super::event::Event;
use mw_wire::WireActorDelta;
use mw_world::ChunkPos;
use std::collections::{BTreeMap, BTreeSet};

/// 默认记住的“已删除实体”条数。
pub const DEFAULT_GONE_CAP: usize = 1 << 16;

/// 生物位姿（毫米与毫度）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pose {
    /// 位置。
    pub pos_mm: [i32; 3],
    /// 速度。
    pub vel_mm_s: [i32; 3],
    /// 朝向。
    pub yaw_mdeg: i32,
}

/// 客户端记录的一个实体：当前区块、驻留号、最近应用的发布序号。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tracked {
    /// 当前所在区块。
    pub chunk: ChunkPos,
    /// 当前驻留号。
    pub res: u64,
    /// 最近应用事件的发布序号。
    pub seq: u64,
    /// 种类槽位。
    pub kind_slot: u32,
    /// 位姿。
    pub pose: Pose,
}

/// 客户端实体集合。每个区块内事件按修订号有序到达；不同区块的事件可以任意交错。
///
/// 规则（见设计文档）：
/// - `Spawned`：实体不存在，或事件序号大于已记录序号，才应用；
/// - `Moved`：区块与驻留号都匹配，且事件序号大于已记录序号，才应用；
/// - `Removed`：区块与驻留号都匹配才删除。
///
/// 迟到的旧出生帧（来自另一个区块）会在实体已被删除后让它重现，所以删除时记下该实体的
/// 删除序号作为下界：序号小于下界的 `Spawned` 被拒绝，序号相等的（同批迁移的新区生成）放行。
/// 下界表有容量上限，满了丢弃序号最小的；被丢弃的实体编号之后不再受保护。
#[derive(Debug)]
pub struct Mirror {
    pub(super) entities: BTreeMap<u64, Tracked>,
    gone: BTreeMap<u64, u64>,
    gone_order: BTreeSet<(u64, u64)>,
    gone_cap: usize,
    /// 每个区块的同步状态与撤销代次，见 `mirror_sync`。
    pub(super) sync: super::mirror_sync::SyncState,
}

impl Default for Mirror {
    fn default() -> Self {
        Self::with_gone_cap(DEFAULT_GONE_CAP)
    }
}

impl Mirror {
    /// 空集合，使用默认的删除下界容量。
    pub fn new() -> Self {
        Self::default()
    }

    /// 空集合，指定记住多少个已删除实体的序号下界。
    pub fn with_gone_cap(cap: usize) -> Self {
        Self {
            entities: BTreeMap::new(),
            gone: BTreeMap::new(),
            gone_order: BTreeSet::new(),
            gone_cap: cap,
            sync: Default::default(),
        }
    }

    pub(super) fn remember_gone(&mut self, id: u64, seq: u64) {
        if self.gone_cap == 0 {
            return;
        }
        if let Some(old) = self.gone.insert(id, seq) {
            self.gone_order.remove(&(old, id));
        }
        self.gone_order.insert((seq, id));
        while self.gone.len() > self.gone_cap {
            let (old_seq, old_id) = self.gone_order.pop_first().expect("non-empty");
            let _ = old_seq;
            self.gone.remove(&old_id);
        }
    }

    /// 出生事件（或快照里的实体）能否应用：不能比已记录的序号旧，也不能比删除下界旧。
    pub(super) fn spawn_allowed(&self, id: u64, seq: u64) -> bool {
        !(self.entities.get(&id).is_some_and(|t| seq <= t.seq)
            || self.gone.get(&id).is_some_and(|&g| seq < g))
    }

    pub(super) fn forget_gone(&mut self, id: u64) {
        if let Some(seq) = self.gone.remove(&id) {
            self.gone_order.remove(&(seq, id));
        }
    }

    /// 应用一个事件；返回是否改变了状态。
    pub fn apply(&mut self, e: &Event) -> bool {
        let id = e.id();
        match e.delta {
            WireActorDelta::Spawned {
                kind_slot,
                pos_mm,
                vel_mm_s,
                yaw_mdeg,
                ..
            } => {
                if !self.spawn_allowed(id, e.seq) {
                    return false;
                }
                self.forget_gone(id);
                let pose = Pose {
                    pos_mm,
                    vel_mm_s,
                    yaw_mdeg,
                };
                let t = Tracked {
                    chunk: e.chunk,
                    res: e.res,
                    seq: e.seq,
                    kind_slot,
                    pose,
                };
                self.entities.insert(id, t);
                true
            }
            WireActorDelta::Moved {
                pos_mm,
                vel_mm_s,
                yaw_mdeg,
                ..
            } => match self.entities.get_mut(&id) {
                Some(t) if t.chunk == e.chunk && t.res == e.res && e.seq > t.seq => {
                    t.seq = e.seq;
                    t.pose = Pose {
                        pos_mm,
                        vel_mm_s,
                        yaw_mdeg,
                    };
                    true
                }
                _ => false,
            },
            WireActorDelta::Removed { .. } => match self.entities.get(&id) {
                Some(t) if t.chunk == e.chunk && t.res == e.res => {
                    self.entities.remove(&id);
                    self.remember_gone(id, e.seq);
                    true
                }
                _ => false,
            },
        }
    }

    /// 按事件顺序应用一帧。
    pub fn apply_all<'a>(&mut self, events: impl IntoIterator<Item = &'a Event>) {
        for e in events {
            self.apply(e);
        }
    }

    /// 某实体当前状态。
    pub fn get(&self, id: u64) -> Option<&Tracked> {
        self.entities.get(&id)
    }

    /// 全部实体（按编号排序）。
    pub fn iter(&self) -> impl Iterator<Item = (&u64, &Tracked)> {
        self.entities.iter()
    }

    /// 实体数量。
    pub fn len(&self) -> usize {
        self.entities.len()
    }

    /// 是否为空。
    pub fn is_empty(&self) -> bool {
        self.entities.is_empty()
    }
}
