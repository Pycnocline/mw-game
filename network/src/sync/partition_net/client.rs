//! 网络客户端：持有镜像和名称表，生成 `MWA2` 请求，应用回复。
//!
//! 服务端处理次序与客户端请求次序独立。按区块先比较订阅代次，再比较服务端处理序号。
//! 本地序号只用于识别已被分页游标取代的首包。换服或重新登录时须重建本地镜像。
//! 主动离开视野后，离开前发出的请求一律丢弃：重新进入时以当时的本地序号为下界。

use super::decode::decode_reply;
use super::msg::*;
use crate::sync::partition::{Mirror, SnapKey, Stage};
use anyhow::{ensure, Context, Result};
use mw_runtime::NameTable;
use mw_wire::{ActorKindTable, ActorReplicator};
use mw_world::ChunkPos;
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug)]
struct Pending {
    key: SnapKey,
    next: u32,
}

#[derive(Clone, Copy, Debug, Default)]
struct Applied {
    epoch: u64,
    server_seq: u64,
    request: u64,
    /// 本地请求序号下界：不大于它的请求发出时本区块尚未进入（或已离开）视野。
    floor: u64,
}

/// 客户端状态：镜像、名称表映射和每个区块正在进行的快照。
pub struct PartClient {
    mirror: Mirror,
    kinds: ActorReplicator,
    pending: BTreeMap<ChunkPos, Pending>,
    next_seq: u64,
    applied: BTreeMap<ChunkPos, Applied>,
}

impl PartClient {
    /// 用本地 `"actor"` 名称表创建客户端。远端槽号靠回复里的名称表重映射成本地句柄。
    pub fn new(local_kinds: &NameTable) -> Self {
        Self {
            mirror: Mirror::new(),
            kinds: ActorReplicator::from_local_names(local_kinds.names()),
            pending: BTreeMap::new(),
            next_seq: 0,
            applied: BTreeMap::new(),
        }
    }

    /// 主动离开视野，丢弃未安装页与已安装实体。重新进入时从新快照开始。
    pub fn leave(&mut self, chunk: ChunkPos) {
        self.pending.remove(&chunk);
        self.applied.remove(&chunk);
        self.mirror.leave(chunk);
    }

    /// 实体镜像。实体里的 `kind_slot` 是远端槽号，用 [`PartClient::local_kind`] 换成本地句柄。
    pub fn mirror(&self) -> &Mirror {
        &self.mirror
    }

    /// 远端槽号对应的本地种类句柄；名称表还没收到该槽，或本地没有这个种类时为 `None`，
    /// 调用方不应把远端槽号直接当本地句柄用。
    pub fn local_kind(&self, remote_slot: u32) -> Option<u32> {
        self.kinds.resolve_slot(remote_slot).ok().map(|(_, h)| h)
    }

    /// 稳定种类名称，供展示端在自己的注册表中查找。名称尚未同步时不展示该槽。
    pub(crate) fn kind_name(&self, slot: u32) -> Option<&str> {
        self.kinds.remote_name(slot)
    }

    /// 已同步的远端名称表长度。
    pub fn table_len(&self) -> u32 {
        self.kinds.remote_table_len()
    }

    /// 为给定区块生成请求：进行中的快照带游标，已同步的带代次与修订号，其余全零。
    pub fn request(&mut self, chunks: &[ChunkPos]) -> PartRequest {
        self.next_seq += 1;
        let items = chunks
            .iter()
            .map(|&chunk| {
                // 初次进入或离开后重进，以本次之前的序号为下界，不保留离开区块的条目。
                self.applied.entry(chunk).or_insert(Applied {
                    floor: self.next_seq - 1,
                    ..Applied::default()
                });
                let mut it = Item::new(chunk);
                if let Some(p) = self.pending.get(&chunk) {
                    it.sub_epoch = p.key.sub_epoch;
                    it.snapshot = p.key.snapshot;
                    it.offset = p.next;
                } else if let Some(s) = self.mirror.synced(chunk) {
                    it.sub_epoch = s.sub_epoch;
                    it.stream_epoch = s.stream_epoch;
                    it.rev = s.rev;
                }
                it
            })
            .collect();
        PartRequest {
            items,
            have_table: self.kinds.remote_table_len(),
            seq: self.next_seq,
        }
    }

    /// 应用一次回复。不合法的回复整体拒绝，已有状态不变（先解码校验，再应用）。
    /// 同一批内逐块过滤已过时的结果，不会错过其他区块的更新。
    pub fn apply(&mut self, req: &PartRequest, raw: &[u8]) -> Result<PartReport> {
        let chunks: Vec<ChunkPos> = req.items.iter().map(|i| i.chunk).collect();
        let reply = decode_reply(raw, &chunks)?;
        let have = self.kinds.remote_table_len();
        ensure!(
            reply.table.base_len == req.have_table && reply.table.base_len <= have,
            "actor table update leaves a gap"
        );
        super::validate::kind_slots(&reply.chunks, reply.table_len)?;
        // 名称表只往后追加：落后的回复带的是已有的前缀，跳过。
        if reply.table.base_len == have && !reply.table.names.is_empty() {
            self.kinds
                .apply_table(&ActorKindTable {
                    base_len: have,
                    names: reply.table.names,
                })
                .context("actor kind table rejected")?;
        }
        let mut report = PartReport {
            table_pending: self.table_len() < reply.table_len,
            ..PartReport::default()
        };
        for (item, r) in req.items.iter().zip(reply.chunks) {
            let chunk = r.chunk;
            // 已离开视野的区块，或离开前发出的请求，在改动镜像前丢弃。
            let Some(last) = self.applied.get(&chunk).copied() else {
                continue;
            };
            if req.seq <= last.floor {
                continue;
            }
            // Deferred 没有读取结果，不能挡住在途的撤权或进度。
            let Some(payload) = r.payload else {
                if reply.server_seq > last.server_seq {
                    report.deferred.push(chunk);
                }
                continue;
            };
            let epoch = match &payload {
                Payload::Revoked { through } => *through,
                Payload::Frames { sub_epoch, .. }
                | Payload::Current { sub_epoch, .. }
                | Payload::Snapshot { sub_epoch, .. } => *sub_epoch,
                Payload::Restart => item.sub_epoch,
            };
            if (epoch, reply.server_seq) <= (last.epoch, last.server_seq) {
                continue;
            }
            if self.obsolete_page(item, &payload, req.seq < last.request) {
                continue;
            }
            self.applied.insert(
                chunk,
                Applied {
                    epoch,
                    server_seq: reply.server_seq,
                    request: req.seq,
                    floor: last.floor,
                },
            );
            if let Payload::Revoked { through } = payload {
                self.mirror.no_access(chunk, through);
                self.pending.remove(&chunk);
                report.no_access.push(chunk);
                continue;
            }
            // 新授权的首包可能先于旧订阅的撤权到达。旧实体不能保留到新快照的末页。
            if epoch > last.epoch && last.epoch != 0 {
                self.mirror.no_access(chunk, last.epoch);
                self.pending.remove(&chunk);
            }
            if self.payload(chunk, payload) && r.status == Status::Complete && !report.table_pending
            {
                report.current.push(chunk);
            } else {
                report.more.push(chunk);
            }
        }
        Ok(report)
    }

    // 已推进的游标不能被并发的重复首页重置。Restart 只作废对应的游标。
    fn obsolete_page(&self, item: &Item, payload: &Payload, older_request: bool) -> bool {
        let pending = self.pending.get(&item.chunk);
        match payload {
            Payload::Restart => pending.is_none_or(|p| p.key.snapshot != item.snapshot),
            Payload::Snapshot {
                sub_epoch,
                stream_epoch,
                offset: 0,
                next,
                ..
            } if older_request && *next != NO_NEXT => pending.is_some_and(|p| {
                p.key.sub_epoch == *sub_epoch && p.key.stream_epoch == *stream_epoch
            }),
            _ => false,
        }
    }

    /// 应用一个区块的负载，返回是否顺利（不顺利时调用方应立即重新请求）。
    fn payload(&mut self, chunk: ChunkPos, p: Payload) -> bool {
        match p {
            Payload::Revoked { .. } => unreachable!("handled before applying data"),
            Payload::Current {
                sub_epoch,
                stream_epoch,
                rev,
            } => self.mirror.synced(chunk).is_some_and(|s| {
                s.sub_epoch == sub_epoch && s.stream_epoch == stream_epoch && s.rev == rev
            }),
            Payload::Frames {
                sub_epoch,
                stream_epoch,
                frames,
            } => {
                for (rev, events) in &frames {
                    // 两次请求可能从同一修订出发，只接收此前没应用过的连续后缀。
                    if self.mirror.synced(chunk).is_some_and(|s| {
                        s.sub_epoch == sub_epoch && s.stream_epoch == stream_epoch && s.rev >= *rev
                    }) {
                        continue;
                    }
                    if !self
                        .mirror
                        .apply_frame(chunk, sub_epoch, stream_epoch, *rev, events)
                    {
                        self.mirror.reset_sync(chunk);
                        return false;
                    }
                }
                true
            }
            Payload::Snapshot {
                sub_epoch,
                stream_epoch,
                rev,
                snapshot,
                offset,
                next,
                entities,
            } => {
                let key = SnapKey {
                    sub_epoch,
                    stream_epoch,
                    rev,
                    snapshot,
                };
                if offset == 0 && !self.mirror.begin_snapshot(chunk, key) {
                    return false;
                }
                if offset != 0 && self.pending.get(&chunk).map(|p| p.key) != Some(key) {
                    return false;
                }
                match self
                    .mirror
                    .stage_page(chunk, key, offset as usize, &entities)
                {
                    Stage::Ok => {}
                    Stage::Dropped | Stage::Gap => {
                        self.pending.remove(&chunk);
                        return false;
                    }
                }
                if next == NO_NEXT {
                    self.pending.remove(&chunk);
                    self.mirror.install_snapshot(chunk, key)
                } else {
                    let next = self
                        .pending
                        .get(&chunk)
                        .filter(|p| p.key == key)
                        .map_or(next, |p| p.next.max(next));
                    self.pending.insert(chunk, Pending { key, next });
                    true
                }
            }
            Payload::Restart => {
                self.mirror.abandon_snapshot(chunk);
                self.pending.remove(&chunk);
                false
            }
        }
    }
}
