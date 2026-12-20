//! 服务端：订阅表、分区历史、快照暂存和当前实体表，按 `MWA2` 请求回复。

use super::codec::{encode_chunk, encode_head, table_bytes};
use super::decode::decode_request;
use super::msg::*;
use crate::sync::partition::{
    History, HistoryConfig, Op, SnapshotStore, StoreConfig, Subscriptions, Tracked,
};
use crate::sync::{PartEvent, PartPose};
use crate::RequestError;
use anyhow::{ensure, Context, Result};
use mw_session::PlayerId;
use mw_wire::WireActorDelta as D;
use mw_world::ChunkPos;
use std::{collections::BTreeMap, sync::Mutex, time::Instant};
use tokio::io::{AsyncRead, AsyncReadExt};

/// 过期清理最多每隔这么久做一次（毫秒），请求路径上不会每次都扫描。
const SWEEP_EVERY_MS: u64 = 250;

/// 服务配置，均可由服务端设置。
#[derive(Clone, Copy, Debug)]
pub struct PartitionConfig {
    /// 单次请求最多的区块数（不超过协议硬上限 [`MAX_REQUEST_CHUNKS`]）。
    pub max_chunks: usize,
    /// 快照每页最多的实体数。
    pub page_entities: usize,
    /// 增量历史容量。
    pub history: HistoryConfig,
    /// 快照暂存容量。
    pub store: StoreConfig,
}
impl Default for PartitionConfig {
    fn default() -> Self {
        Self {
            max_chunks: 64,
            page_entities: 4096,
            history: HistoryConfig::default(),
            store: StoreConfig::default(),
        }
    }
}

type Authorize = dyn Fn(&[u8; 32]) -> Option<(PlayerId, u64)> + Send + Sync;

pub(super) struct State {
    pub(super) history: History,
    pub(super) subs: Subscriptions,
    pub(super) store: SnapshotStore,
    /// 每个区块当前的实体，由发布的事件维护；快照直接取它，与历史修订号同步。
    pub(super) live: BTreeMap<ChunkPos, BTreeMap<u64, Tracked>>,
    swept_at: u64,
    pub(super) stats: super::PartitionStats,
}

/// 分区生物同步服务。宿主在世界推进后调用 [`PartitionService::publish`]，在视野变化时调用
/// `grant`/`revoke`，区块卸载时调用 `unload`，玩家离线时调用 `forget_player`，并定期调用
/// `maintain` 清理无人续传的过期快照（请求路径上也会顺带清理）。
pub struct PartitionService {
    started: Instant,
    pub(super) cfg: PartitionConfig,
    names: Vec<String>,
    authorize: Box<Authorize>,
    pub(super) state: Mutex<State>,
}

impl PartitionService {
    /// 创建服务。`names` 是权威的生物种类名称表（槽号即下标），随回复下发给已鉴权的客户端。
    /// 校验函数每次都须校验完整票据，只返回票据所属的（玩家，会话代次）。
    pub fn new(
        cfg: PartitionConfig,
        names: Vec<String>,
        authorize: impl Fn(&[u8; 32]) -> Option<(PlayerId, u64)> + Send + Sync + 'static,
    ) -> Result<Self> {
        ensure!(
            cfg.page_entities > 0,
            "actor page must hold at least one entity"
        );
        ensure!(
            (1..=MAX_REQUEST_CHUNKS).contains(&cfg.max_chunks),
            "max_chunks must be within 1..={MAX_REQUEST_CHUNKS}"
        );
        ensure!(
            names
                .iter()
                .all(|n| (1..=MAX_NAME_BYTES).contains(&n.len())),
            "actor kind names must be 1..={MAX_NAME_BYTES} bytes"
        );
        Ok(Self {
            started: Instant::now(),
            cfg,
            names,
            authorize: Box::new(authorize),
            state: Mutex::new(State {
                history: History::new(cfg.history),
                subs: Subscriptions::new(),
                store: SnapshotStore::new(cfg.store),
                live: BTreeMap::new(),
                swept_at: 0,
                stats: Default::default(),
            }),
        })
    }

    pub(super) fn lock(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// 发布一批操作并更新当前实体表。返回发布序号。
    pub fn publish(&self, ops: &[Op]) -> Option<u64> {
        let mut st = self.lock();
        let (seq, events) = st.history.publish_events(ops)?;
        for e in &events {
            apply_live(&mut st.live, e);
        }
        Some(seq)
    }

    /// 授予视野，返回订阅代次。
    pub fn grant(&self, player: PlayerId, chunk: ChunkPos) -> u64 {
        self.lock().subs.grant(player, chunk)
    }

    /// 撤销视野并丢弃该玩家在这个区块的暂存快照。
    pub fn revoke(&self, player: PlayerId, chunk: ChunkPos) -> bool {
        let mut st = self.lock();
        st.store.drop_player_chunk(player, chunk);
        st.subs.revoke(player, chunk)
    }

    /// 撤销玩家的全部视野。
    pub fn revoke_player(&self, player: PlayerId) -> Vec<ChunkPos> {
        let mut st = self.lock();
        st.store.drop_player(player);
        st.subs.revoke_player(player)
    }

    /// 玩家离线：清掉订阅记录与暂存快照。
    pub fn forget_player(&self, player: PlayerId) {
        let mut st = self.lock();
        st.store.drop_player(player);
        st.subs.forget_player(player);
    }

    /// 区块卸载：丢弃历史、当前实体与所有人的暂存快照。再次发布时流代次更新。
    pub fn unload(&self, chunk: ChunkPos) {
        let mut st = self.lock();
        st.history.unload(chunk);
        st.store.drop_chunk(chunk);
        st.live.remove(&chunk);
    }

    /// 清理过期的暂存快照，返回清理数。宿主可以定期调用；请求路径上也会顺带清理。
    pub fn maintain(&self) -> usize {
        let now = self.now_ms();
        self.lock().store.expire(now)
    }

    #[cfg(test)]
    pub(super) fn maintain_at(&self, now: u64) -> usize {
        self.lock().store.expire(now)
    }

    /// 当前暂存字节与快照数，用于校准预算。
    pub fn staged(&self) -> (usize, usize) {
        let s = self.lock().store.stats();
        (s.bytes, s.staged)
    }

    fn now_ms(&self) -> u64 {
        self.started.elapsed().as_millis() as u64
    }

    pub(crate) async fn respond(&self, reader: &mut (impl AsyncRead + Unpin)) -> Result<Vec<u8>> {
        let mut ticket = [0u8; 32];
        reader.read_exact(&mut ticket).await?;
        let have_table = reader.read_u32_le().await?;
        let n = reader.read_u16_le().await? as usize;
        ensure!(n <= self.cfg.max_chunks, "too many chunks");
        let mut body = have_table.to_le_bytes().to_vec();
        body.extend((n as u16).to_le_bytes());
        body.resize(6 + n * 48, 0);
        reader.read_exact(&mut body[6..]).await?;
        self.handle(&ticket, &body)
    }

    /// 处理一个请求（票据之后的请求体，不含 4 字节标记），返回编码后的回复。
    pub fn handle(&self, ticket: &[u8; 32], body: &[u8]) -> Result<Vec<u8>> {
        self.handle_at(ticket, body, self.now_ms())
    }

    /// 同 [`PartitionService::handle`]，时钟由调用方给出（毫秒），测试用它推进时间。
    pub fn handle_at(&self, ticket: &[u8; 32], body: &[u8], now: u64) -> Result<Vec<u8>> {
        let (player, _) = (self.authorize)(ticket).context("actor access denied")?;
        let (have_table, items) = decode_request(body, self.cfg.max_chunks)?;
        let have = have_table as usize;
        // 客户端的表比服务端长，说明两边不是同一份世界，无法继续。
        ensure!(have <= self.names.len(), RequestError::Rejected);
        let table = self.table_update(have);
        let mut out = Vec::new();
        encode_head(&mut out, &table, items.len());
        debug_assert_eq!(out.len(), table_bytes(&table) + 2);
        let mut st = self.lock();
        if now.saturating_sub(st.swept_at) >= SWEEP_EVERY_MS {
            st.swept_at = now;
            st.store.expire(now);
        }
        for (i, item) in items.iter().enumerate() {
            // 每个后续区块至少要留下一条 `Deferred`/`NoAccess` 的位置，所以这一项放得下的
            // 任何回复都必须算上其余项的保底开销。
            let later = (items.len() - i - 1) * RECORD_MIN;
            let room = MAX_REPLY_BYTES.saturating_sub(out.len() + later);
            let reply = self.one(&mut st, player, item, room, now);
            let before = out.len();
            encode_chunk(&mut out, &reply);
            st.stats.record(item, &reply);
            debug_assert_eq!(out.len() - before, super::codec::chunk_bytes(&reply));
            ensure!(
                out.len() + later <= MAX_REPLY_BYTES,
                "actor reply exceeds budget"
            );
        }
        Ok(out)
    }

    /// 客户端缺的名称，限制在一次回复的名称表字节预算内；剩下的下次再发。
    fn table_update(&self, have: usize) -> TableUpdate {
        let mut bytes = 6;
        let mut names = Vec::new();
        for n in &self.names[have..] {
            if bytes + 2 + n.len() > MAX_TABLE_BYTES {
                break;
            }
            bytes += 2 + n.len();
            names.push(n.clone());
        }
        TableUpdate {
            base_len: have as u32,
            names,
        }
    }
}

fn apply_live(live: &mut BTreeMap<ChunkPos, BTreeMap<u64, Tracked>>, e: &PartEvent) {
    match e.delta {
        D::Spawned {
            id,
            kind_slot,
            pos_mm,
            vel_mm_s,
            yaw_mdeg,
        } => {
            let t = Tracked {
                chunk: e.chunk,
                res: e.res,
                seq: e.seq,
                kind_slot,
                pose: PartPose {
                    pos_mm,
                    vel_mm_s,
                    yaw_mdeg,
                },
            };
            live.entry(e.chunk).or_default().insert(id, t);
        }
        D::Moved {
            id,
            pos_mm,
            vel_mm_s,
            yaw_mdeg,
        } => {
            if let Some(t) = live
                .get_mut(&e.chunk)
                .and_then(|m| m.get_mut(&id))
                .filter(|t| t.res == e.res)
            {
                t.seq = e.seq;
                t.pose = PartPose {
                    pos_mm,
                    vel_mm_s,
                    yaw_mdeg,
                };
            }
        }
        D::Removed { id } => {
            if let Some(m) = live.get_mut(&e.chunk) {
                if m.get(&id).is_some_and(|t| t.res == e.res) {
                    m.remove(&id);
                }
                if m.is_empty() {
                    live.remove(&e.chunk);
                }
            }
        }
    }
}
