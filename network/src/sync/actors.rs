//! 生物种类名称表与增量位姿的发布与客户端重映射状态机。

use super::wire;
use anyhow::{bail, ensure, Context, Result};
use mw_runtime::{ActorDelta, Handle, NameTable};
use mw_wire::{
    decode_actor_deltas, decode_actor_table, encode_actor_deltas, encode_actor_table, open,
    try_seal, ActorDeltaBatch, ActorKindTable, ActorReplicator, Kind, ReplicatedActor,
    WireActorDelta, WIRE_VERSION,
};
use std::collections::VecDeque;

pub(super) const MAX_BATCHES_PER_REPLY: usize = 256;
/// 单次回复的总字节上限，含帧数计数与每帧 4 字节长度前缀。
pub const MAX_REPLY_BYTES: usize = 4 << 20;

/// 将运行期生物增量转换为线缆协议增量。
pub fn delta_to_wire(delta: &ActorDelta) -> WireActorDelta {
    match *delta {
        ActorDelta::Spawned(rec) => WireActorDelta::Spawned {
            id: rec.id,
            kind_slot: rec.kind.0,
            pos_mm: rec.pose.pos_mm,
            vel_mm_s: rec.pose.vel_mm_s,
            yaw_mdeg: rec.pose.yaw_mdeg,
        },
        ActorDelta::Moved { id, pose } => WireActorDelta::Moved {
            id,
            pos_mm: pose.pos_mm,
            vel_mm_s: pose.vel_mm_s,
            yaw_mdeg: pose.yaw_mdeg,
        },
        ActorDelta::Removed { id } => WireActorDelta::Removed { id },
    }
}

/// 服务端生物种类名称表与增量帧发布器。
#[derive(Debug, Clone)]
pub struct ActorPublication {
    names: Vec<String>,
    rev: u64,
    /// 只保留最近 `MAX_BATCHES_PER_REPLY` 帧；更落后的客户端本来就会被拒绝。
    frames: VecDeque<Vec<u8>>,
    /// 已淘汰的帧数，即 `frames[0]` 对应的基准修订号。
    dropped: u64,
}

impl ActorPublication {
    /// 以权威 `"actor"` 名称表初始化发布器。
    pub fn new(kinds: &NameTable) -> Result<Self> {
        let names = kinds.names().to_vec();
        let table = ActorKindTable {
            base_len: 0,
            names: names.clone(),
        };
        let _ = wire(try_seal(
            WIRE_VERSION,
            Kind::ActorTable,
            &encode_actor_table(&table),
        ))?;
        Ok(Self {
            names,
            rev: 0,
            frames: VecDeque::new(),
            dropped: 0,
        })
    }

    /// 当前已发布种类名称表。
    pub fn names(&self) -> &[String] {
        &self.names
    }

    /// 当前增量修订号。
    pub fn revision(&self) -> u64 {
        self.rev
    }

    /// 构造从 `base_len` 开始的追加种类名称表帧。
    pub fn table_frame_from(&self, base_len: u32) -> Result<Option<Vec<u8>>> {
        let len = self.names.len() as u32;
        ensure!(base_len <= len, "actor table base out of range");
        if base_len == len {
            return Ok(None);
        }
        let update = ActorKindTable {
            base_len,
            names: self.names[base_len as usize..].to_vec(),
        };
        let frame = wire(try_seal(
            WIRE_VERSION,
            Kind::ActorTable,
            &encode_actor_table(&update),
        ))?;
        Ok(Some(frame))
    }

    /// 在表尾追加新种类名称并返回对应的增量名称表帧。
    pub fn extend_table(&mut self, appended: &[String]) -> Result<Vec<u8>> {
        let base_len = self.names.len() as u32;
        for name in appended {
            ensure!(!name.is_empty(), "empty actor kind name");
            ensure!(
                !self.names.iter().any(|existing| existing == name),
                "duplicate actor kind name"
            );
        }
        let update = ActorKindTable {
            base_len,
            names: appended.to_vec(),
        };
        let frame = wire(try_seal(
            WIRE_VERSION,
            Kind::ActorTable,
            &encode_actor_table(&update),
        ))?;
        self.names.extend_from_slice(appended);
        Ok(frame)
    }

    /// 将一批运行期生物增量编码为下一修订号的线缆帧；空批返回 `Ok(None)`。
    pub fn publish_deltas(&mut self, deltas: &[ActorDelta]) -> Result<Option<Vec<u8>>> {
        if deltas.is_empty() {
            return Ok(None);
        }
        let table_len = self.names.len() as u32;
        let mut wire_deltas = Vec::with_capacity(deltas.len());
        for delta in deltas {
            if let ActorDelta::Spawned(rec) = delta {
                ensure!(
                    rec.kind.0 < table_len,
                    "actor kind slot {} missing from table",
                    rec.kind.0
                );
            }
            wire_deltas.push(delta_to_wire(delta));
        }
        let base_rev = self.rev;
        let new_rev = base_rev.checked_add(1).context("actor revision overflow")?;
        let batch = ActorDeltaBatch {
            base_rev,
            new_rev,
            deltas: wire_deltas,
        };
        let frame = wire(try_seal(
            WIRE_VERSION,
            Kind::ActorDelta,
            &encode_actor_deltas(&batch),
        ))?;
        self.rev = new_rev;
        self.frames.push_back(frame.clone());
        if self.frames.len() > MAX_BATCHES_PER_REPLY {
            self.frames.pop_front();
            self.dropped += 1;
        }
        Ok(Some(frame))
    }

    /// 导出 `(table_frame, delta_frames)` 供客户端按增量追赶。
    pub fn updates_since(&self, have_table_len: u32, have_rev: u64) -> Result<Vec<Vec<u8>>> {
        ensure!(have_rev <= self.rev, "client actor revision ahead of host");
        let mut out = Vec::new();
        if let Some(frame) = self.table_frame_from(have_table_len)? {
            out.push(frame);
        }
        ensure!(
            self.rev - have_rev <= MAX_BATCHES_PER_REPLY as u64,
            "too many pending actor delta batches"
        );
        let start = (have_rev - self.dropped) as usize;
        out.extend(self.frames.iter().skip(start).cloned());
        Ok(out)
    }

    /// 同 [`Self::updates_since`]，但回复总大小不超过 `budget` 字节。
    ///
    /// 先按长度挑选，再只复制选中的帧，超出预算的部分不会被组装。超出时按完整增量批次截断，
    /// 客户端应用后修订号前进，下一次请求从那里继续追赶。名称表帧在前，必须整帧放得下。
    pub fn updates_within(
        &self,
        have_table_len: u32,
        have_rev: u64,
        budget: usize,
    ) -> Result<Vec<Vec<u8>>> {
        ensure!(have_rev <= self.rev, "client actor revision ahead of host");
        ensure!(
            self.rev - have_rev <= MAX_BATCHES_PER_REPLY as u64,
            "too many pending actor delta batches"
        );
        let mut out = Vec::new();
        let mut total = 4; // 帧数计数
        if let Some(frame) = self.table_frame_from(have_table_len)? {
            total += 4 + frame.len();
            ensure!(total <= budget, "actor table exceeds reply budget");
            out.push(frame);
        }
        let start = (have_rev - self.dropped) as usize;
        for frame in self.frames.iter().skip(start) {
            total += 4 + frame.len();
            if total > budget {
                break;
            }
            out.push(frame.clone());
        }
        Ok(out)
    }

    /// 当前仍保留的增量帧数，上限为单次回复允许的批数。
    pub fn retained_batches(&self) -> usize {
        self.frames.len()
    }
}

/// 客户端生物同步状态机，按本地 `"actor"` 名称表重映射远端句柄。
#[derive(Debug, Clone)]
pub struct ActorClient {
    replicator: ActorReplicator,
}

impl ActorClient {
    /// 使用本地 `"actor"` 名称表构建客户端同步状态。
    pub fn new(local_kinds: &NameTable) -> Self {
        Self {
            replicator: ActorReplicator::from_local_names(local_kinds.names()),
        }
    }

    /// 应用一帧 `Kind::ActorTable`。
    pub fn apply_table_frame(&mut self, frame: &[u8]) -> Result<()> {
        let (_, kind, payload) = wire(open(frame))?;
        ensure!(kind == Kind::ActorTable, "expected actor table frame");
        let update = wire(decode_actor_table(payload))?;
        self.replicator.apply_table(&update)?;
        Ok(())
    }

    /// 应用一帧 `Kind::ActorDelta`。
    pub fn apply_delta_frame(&mut self, frame: &[u8]) -> Result<()> {
        let (_, kind, payload) = wire(open(frame))?;
        ensure!(kind == Kind::ActorDelta, "expected actor delta frame");
        let batch = wire(decode_actor_deltas(
            payload,
            self.replicator.remote_table_len(),
        ))?;
        self.replicator.apply_batch(&batch)?;
        Ok(())
    }

    /// 按帧类型分发并应用一帧名称表或增量。
    pub fn apply_frame(&mut self, frame: &[u8]) -> Result<()> {
        let (_, kind, _) = wire(open(frame))?;
        match kind {
            Kind::ActorTable => self.apply_table_frame(frame),
            Kind::ActorDelta => self.apply_delta_frame(frame),
            other => bail!("unexpected actor sync frame {other:?}"),
        }
    }

    /// 读取远端已同步名称表长度。
    pub fn remote_table_len(&self) -> u32 {
        self.replicator.remote_table_len()
    }

    /// 读取已应用的最新修订号。
    pub fn revision(&self) -> u64 {
        self.replicator.revision()
    }

    /// 查询同步后的实体状态。
    pub fn get(&self, id: u64) -> Option<&ReplicatedActor> {
        self.replicator.get(id)
    }

    /// 返回实体映射后的本地种类句柄。
    pub fn local_handle(&self, id: u64) -> Option<Handle> {
        self.replicator.get(id).map(|a| Handle(a.kind_handle))
    }

    /// 当前活跃的同步实体数量。
    pub fn len(&self) -> usize {
        self.replicator.len()
    }

    /// 是否没有同步实体。
    pub fn is_empty(&self) -> bool {
        self.replicator.is_empty()
    }
}
