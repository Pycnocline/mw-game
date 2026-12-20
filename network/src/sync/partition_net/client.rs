//! 网络客户端：持有镜像和名称表，生成 `MWA2` 请求，应用回复。
//!
//! 每个请求带一个本地递增的序号。回复可能乱序或迟到（连接重试、两路并发）：某个区块只接受
//! 仍在视野中且序号大于已应用最大序号的回复。重复或迟到的记录在改动镜像前丢弃。

use super::codec::encode_request;
use super::decode::decode_reply;
use super::msg::*;
use crate::sync::partition::{Mirror, SnapKey, Stage};
use crate::{limits::REQUEST_DEADLINE, session::Session, trust::Trust, Mode, Transport};
use anyhow::{ensure, Context, Result};
use mw_runtime::NameTable;
use mw_wire::{ActorKindTable, ActorReplicator};
use mw_world::ChunkPos;
use std::{collections::BTreeMap, net::SocketAddr};
use tokio::{io::AsyncReadExt, time::timeout};

/// 一次回复应用后的汇总，调用方据此决定下一轮请求哪些区块。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PartReport {
    /// 已追平的区块。
    pub current: Vec<ChunkPos>,
    /// 还没完的区块（增量被截断、快照有后续页或装完后仍落后、对不上要重来），应立即再请求。
    pub more: Vec<ChunkPos>,
    /// 本次没有处理到的区块，稍后再请求。
    pub deferred: Vec<ChunkPos>,
    /// 无权访问的区块：本地实体已清理。
    pub no_access: Vec<ChunkPos>,
}

/// 一个已生成的请求：请求项、客户端已有的名称表长度和本地序号。
#[derive(Clone, Debug)]
pub struct PartRequest {
    /// 各区块请求项。
    pub items: Vec<Item>,
    /// 客户端已有的名称表长度。
    pub have_table: u32,
    /// 本地请求序号，随请求递增。
    pub seq: u64,
}

#[derive(Clone, Copy, Debug)]
struct Pending {
    key: SnapKey,
    next: u32,
}

/// 客户端状态：镜像、名称表映射和每个区块正在进行的快照。
pub struct PartClient {
    mirror: Mirror,
    kinds: ActorReplicator,
    pending: BTreeMap<ChunkPos, Pending>,
    next_seq: u64,
    applied: BTreeMap<ChunkPos, u64>,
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
                self.applied.entry(chunk).or_insert(self.next_seq - 1);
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
    /// 某个区块的回复比已应用过的更晚发出的回复还旧，就只丢这个区块，不改镜像。
    pub fn apply(&mut self, req: &PartRequest, raw: &[u8]) -> Result<PartReport> {
        let chunks: Vec<ChunkPos> = req.items.iter().map(|i| i.chunk).collect();
        let reply = decode_reply(raw, &chunks)?;
        let have = self.kinds.remote_table_len();
        ensure!(
            reply.table.base_len <= have,
            "actor table update leaves a gap"
        );
        // 名称表只往后追加：落后的回复带的是已有的前缀，跳过。
        if reply.table.base_len == have && !reply.table.names.is_empty() {
            self.kinds
                .apply_table(&ActorKindTable {
                    base_len: have,
                    names: reply.table.names,
                })
                .context("actor kind table rejected")?;
        }
        let mut report = PartReport::default();
        for (item, r) in req.items.iter().zip(reply.chunks) {
            let chunk = r.chunk;
            if self.applied.get(&chunk).is_none_or(|&s| req.seq <= s) {
                continue;
            }
            self.applied.insert(chunk, req.seq);
            match r.status {
                Status::NoAccess => {
                    self.mirror.no_access(chunk, item.sub_epoch);
                    self.pending.remove(&chunk);
                    report.no_access.push(chunk);
                }
                Status::Deferred => report.deferred.push(chunk),
                Status::Complete | Status::Partial => {
                    let ok = self.payload(chunk, r.payload.context("missing payload")?);
                    if ok && r.status == Status::Complete {
                        report.current.push(chunk);
                    } else {
                        report.more.push(chunk);
                    }
                }
            }
        }
        Ok(report)
    }

    /// 应用一个区块的负载，返回是否顺利（不顺利时调用方应立即重新请求）。
    fn payload(&mut self, chunk: ChunkPos, p: Payload) -> bool {
        match p {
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
                    self.pending.remove(&chunk);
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

/// 通过加密连接同步一批区块（每次新建会话）。
pub async fn sync_partition(
    addr: SocketAddr,
    mode: Mode,
    trust: Trust,
    ticket: [u8; 32],
    client: &mut PartClient,
    chunks: &[ChunkPos],
) -> Result<(Transport, PartReport)> {
    sync_partition_with(&Session::new(addr, trust), mode, ticket, client, chunks).await
}

/// 在调用方持有的会话上同步，轮询时复用同一条连接。
pub async fn sync_partition_with(
    session: &Session,
    mode: Mode,
    ticket: [u8; 32],
    client: &mut PartClient,
    chunks: &[ChunkPos],
) -> Result<(Transport, PartReport)> {
    ensure!(
        chunks.len() <= MAX_REQUEST_CHUNKS,
        "at most {MAX_REQUEST_CHUNKS} chunks per request"
    );
    let req = client.request(chunks);
    let query = encode_request(&ticket, req.have_table, &req.items);
    let (transport, mut reply) = session.request(mode, &query).await?;
    let raw = read_reply(&mut reply, REQUEST_DEADLINE).await?;
    let report = client.apply(&req, &raw)?;
    Ok((transport, report))
}

/// 回复没有总长度前缀，读到流结束；总量先限制再收，不信任对端。
async fn read_reply(
    reader: &mut (impl tokio::io::AsyncRead + Unpin),
    deadline: std::time::Duration,
) -> Result<Vec<u8>> {
    let mut buf = Vec::new();
    let mut bounded = reader.take(MAX_REPLY_BYTES as u64 + 1);
    timeout(deadline, bounded.read_to_end(&mut buf))
        .await
        .map_err(|_| crate::RequestError::Timeout)??;
    ensure!(buf.len() <= MAX_REPLY_BYTES, "actor reply exceeds budget");
    Ok(buf)
}

#[tokio::test]
async fn stalled_reply_body_reports_a_retryable_timeout() {
    use crate::RequestError;
    use tokio::io::AsyncWriteExt;

    let (mut tx, mut rx) = tokio::io::duplex(8);
    tx.write_all(&[1]).await.unwrap();
    let err = read_reply(&mut rx, std::time::Duration::ZERO)
        .await
        .unwrap_err();
    assert_eq!(RequestError::of(&err), Some(RequestError::Timeout));
}
