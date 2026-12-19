//! 世界生物的通用生命周期存储：整数位姿、区块停放与确定性被动游走。

use super::actors_motion::advance_actor;
use super::blocks::ChunkPos;
use crate::registry::Handle;
use crate::remap::NameRemap;
use mw_save::{Reader, Writer};
use std::collections::{BTreeMap, BTreeSet};

/// 生物在分类注册表中的种类名称。
pub const ACTOR_KIND: &str = "actor";

const CHUNK_MM: i32 = 16_000;

/// 实体在区块卸载时的留存策略。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Residency {
    /// 卸载区块时移入停放桶，重载后原样唤醒。
    Persistent,
    /// 卸载区块时直接销毁并发送移除增量。
    Ephemeral,
}

/// 底座用于碰撞占位、被动移动与卸载策略的通用规格。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ActorSpec {
    /// 水平半宽（毫米）。
    pub half_width_mm: i32,
    /// 身高（毫米）。
    pub height_mm: i32,
    /// 被动巡游速度（毫米/秒）。
    pub speed_mm_s: i32,
    /// 区块卸载时的留存策略。
    pub residency: Residency,
}

/// 实体的整数位姿与速度，便于确定性模拟与联机增量传输。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ActorPose {
    /// 世界坐标（毫米，依次为 x、y、z）。
    pub pos_mm: [i32; 3],
    /// 线速度（毫米/秒，依次为 x、y、z）。
    pub vel_mm_s: [i32; 3],
    /// 朝向角（毫度，0..360_000）。
    pub yaw_mdeg: i32,
}

impl ActorPose {
    /// 换算所属 16×16×16 区块（1 方块 = 1000 毫米，负坐标向下取整）。
    pub const fn chunk(self) -> ChunkPos {
        ChunkPos {
            x: self.pos_mm[0].div_euclid(CHUNK_MM),
            y: self.pos_mm[1].div_euclid(CHUNK_MM),
            z: self.pos_mm[2].div_euclid(CHUNK_MM),
        }
    }
}

/// 世界中的一条活跃或已停放实体记录。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ActorRecord {
    /// 世界内单调递增的实体编号。
    pub id: u64,
    /// 种类在当前运行期注册表中的句柄。
    pub kind: Handle,
    /// 当前整数位姿。
    pub pose: ActorPose,
    /// 卸载区块时的留存策略。
    pub residency: Residency,
    /// 下一次被动转向的游戏时间（毫秒）。
    pub next_turn_ms: u64,
}

/// 同步给观察者或客户端的实体生命周期增量。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActorDelta {
    /// 实体进入活跃集（生成或区块重载唤醒）。
    Spawned(ActorRecord),
    /// 实体位姿变化。
    Moved {
        /// 实体编号。
        id: u64,
        /// 最新位姿。
        pose: ActorPose,
    },
    /// 实体离开活跃集（销毁或区块卸载）。
    Removed {
        /// 实体编号。
        id: u64,
    },
}

/// 维护活跃与停放生物记录的通用台账。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ActorBook {
    pub(super) next_id: u64,
    pub(super) active: BTreeMap<u64, ActorRecord>,
    pub(super) parked: BTreeMap<ChunkPos, BTreeMap<u64, ActorRecord>>,
    pub(super) by_chunk: BTreeMap<ChunkPos, BTreeSet<u64>>,
    pub(super) rem: BTreeMap<u64, [i32; 3]>,
}

impl ActorBook {
    /// 建立空的实体台账。
    pub fn new() -> Self {
        Self::default()
    }
    /// 活跃实体总数。
    pub fn len(&self) -> usize {
        self.active.len()
    }
    /// 活跃实体集是否为空。
    pub fn is_empty(&self) -> bool {
        self.active.is_empty()
    }
    /// 停放桶中的持久实体总数。
    pub fn parked_len(&self) -> usize {
        self.parked.values().map(BTreeMap::len).sum()
    }
    /// 生成一个活跃实体并返回其单调编号。
    pub fn spawn(&mut self, kind: Handle, spec: ActorSpec, pose: ActorPose, now_ms: u64) -> u64 {
        let id = self.next_id;
        self.next_id = self.next_id.saturating_add(1);
        let rec = ActorRecord {
            id,
            kind,
            pose,
            residency: spec.residency,
            next_turn_ms: now_ms,
        };
        self.by_chunk.entry(pose.chunk()).or_default().insert(id);
        self.active.insert(id, rec);
        id
    }
    /// 按编号移除活跃实体，返回被移除的记录。
    pub fn remove(&mut self, id: u64) -> Option<ActorRecord> {
        let rec = self.active.remove(&id)?;
        self.detach_chunk(rec.pose.chunk(), id);
        self.rem.remove(&id);
        Some(rec)
    }
    /// 直接更新活跃实体的位姿并在跨区块时同步更新区块索引。
    pub fn set_pose(&mut self, id: u64, pose: ActorPose) -> Option<ActorDelta> {
        let old_chunk = {
            let rec = self.active.get_mut(&id)?;
            if rec.pose == pose {
                return None;
            }
            let old_chunk = rec.pose.chunk();
            rec.pose = pose;
            old_chunk
        };
        self.rem.remove(&id);
        let new_chunk = pose.chunk();
        if new_chunk != old_chunk {
            self.detach_chunk(old_chunk, id);
            self.by_chunk.entry(new_chunk).or_default().insert(id);
        }
        Some(ActorDelta::Moved { id, pose })
    }
    /// 设置活跃实体下一次被动转向时刻（设为 `u64::MAX` 可暂停被动游走）。
    pub fn set_next_turn_ms(&mut self, id: u64, next_turn_ms: u64) -> bool {
        let Some(rec) = self.active.get_mut(&id) else {
            return false;
        };
        rec.next_turn_ms = next_turn_ms;
        true
    }
    /// 查询活跃实体记录。
    pub fn get(&self, id: u64) -> Option<&ActorRecord> {
        self.active.get(&id)
    }
    /// 按编号升序遍历全部活跃实体。
    pub fn active(&self) -> impl Iterator<Item = &ActorRecord> {
        self.active.values()
    }
    /// 遍历停放桶中的全部持久实体记录。
    pub fn parked(&self) -> impl Iterator<Item = &ActorRecord> {
        self.parked.values().flat_map(BTreeMap::values)
    }
    /// 按编号升序返回指定区块内的全部活跃实体。
    pub fn in_chunk(&self, chunk: ChunkPos) -> Vec<&ActorRecord> {
        let Some(ids) = self.by_chunk.get(&chunk) else {
            return Vec::new();
        };
        ids.iter().filter_map(|id| self.active.get(id)).collect()
    }
    /// 按编号升序返回指定区块停放桶内的全部持久实体。
    pub fn parked_in_chunk(&self, chunk: ChunkPos) -> Vec<&ActorRecord> {
        self.parked
            .get(&chunk)
            .map(|b| b.values().collect())
            .unwrap_or_default()
    }
    /// 卸载区块：持久实体移入停放桶，临时实体销毁；两者均发出移除增量。
    pub fn unload_chunk(&mut self, chunk: ChunkPos) -> Vec<ActorDelta> {
        let Some(ids) = self.by_chunk.remove(&chunk) else {
            return Vec::new();
        };
        let mut deltas = Vec::with_capacity(ids.len());
        for id in ids {
            if let Some(rec) = self.active.remove(&id) {
                if rec.residency == Residency::Persistent {
                    self.parked.entry(chunk).or_default().insert(id, rec);
                } else {
                    self.rem.remove(&id);
                }
                deltas.push(ActorDelta::Removed { id });
            }
        }
        deltas
    }
    /// 重载区块：唤醒停放桶内的持久实体并发出生成增量。
    pub fn load_chunk(&mut self, chunk: ChunkPos) -> Vec<ActorDelta> {
        let Some(bucket) = self.parked.remove(&chunk) else {
            return Vec::new();
        };
        let mut deltas = Vec::with_capacity(bucket.len());
        for (id, rec) in bucket {
            self.by_chunk
                .entry(rec.pose.chunk())
                .or_default()
                .insert(id);
            self.active.insert(id, rec);
            deltas.push(ActorDelta::Spawned(rec));
        }
        deltas
    }
    /// 使用纯整数算术推进被动游走，分段与单步推进保持完全一致。
    pub fn step_passive(
        &mut self,
        now_ms: u64,
        dt_ms: u64,
        seed: u64,
        specs: &BTreeMap<Handle, ActorSpec>,
    ) -> Vec<ActorDelta> {
        let end_ms = now_ms.saturating_add(dt_ms);
        if end_ms == now_ms {
            return Vec::new();
        }
        let (mut moved, mut deltas) = (Vec::new(), Vec::new());
        for (&id, rec) in &mut self.active {
            let Some(spec) = specs.get(&rec.kind) else {
                continue;
            };
            let (old_pose, old_chunk) = (rec.pose, rec.pose.chunk());
            let mut rem = self.rem.get(&id).copied().unwrap_or([0; 3]);
            advance_actor(rec, &mut rem, now_ms, end_ms, seed, spec.speed_mm_s);
            if rem == [0; 3] {
                self.rem.remove(&id);
            } else {
                self.rem.insert(id, rem);
            }
            if rec.pose != old_pose {
                let new_chunk = rec.pose.chunk();
                if new_chunk != old_chunk {
                    moved.push((id, old_chunk, new_chunk));
                }
                deltas.push(ActorDelta::Moved { id, pose: rec.pose });
            }
        }
        for (id, old_chunk, new_chunk) in moved {
            self.detach_chunk(old_chunk, id);
            self.by_chunk.entry(new_chunk).or_default().insert(id);
        }
        deltas
    }
    /// 以带版本号的小端格式写入全部活跃与停放记录。
    pub fn encode(&self, w: &mut Writer) {
        super::actors_codec::encode_book(self, w);
    }
    /// 解码台账并按 `NameRemap` 重映射种类句柄；未知或未装配种类直接报错。
    pub fn decode_mapped(r: &mut Reader<'_>, remap: Option<&NameRemap>) -> Result<Self, String> {
        super::actors_codec::decode_book(r, remap)
    }
    fn detach_chunk(&mut self, chunk: ChunkPos, id: u64) {
        if let Some(ids) = self.by_chunk.get_mut(&chunk) {
            ids.remove(&id);
            if ids.is_empty() {
                self.by_chunk.remove(&chunk);
            }
        }
    }
}
