//! 服务端固定版本快照暂存。
//!
//! 首次请求（或落后、流代次变化）时，宿主把区块在某一版本（流代次，修订号）的完整实体集合交给
//! 这里，之后各页都读同一份不可变数据，世界照常推进也不会让分页重启；客户端收齐后从该版本之后的
//! 增量追赶。暂存有期限和字节预算（玩家与全服两级），超限时拒绝新的快照，不挤掉别人正在收的。

use super::mirror::Tracked;
use super::snapshot_types::*;
use mw_session::PlayerId;
use mw_world::ChunkPos;
use std::{collections::BTreeMap, sync::Arc};

struct Staged {
    player: PlayerId,
    chunk: ChunkPos,
    sub_epoch: u64,
    version: Version,
    entities: Arc<[(u64, Tracked)]>,
    bytes: usize,
    deadline: u64,
    finished: bool,
}

/// 快照暂存区。
pub struct SnapshotStore {
    cfg: StoreConfig,
    next_id: u64,
    staged: BTreeMap<SnapshotId, Staged>,
    by_key: BTreeMap<(PlayerId, ChunkPos), SnapshotId>,
    per_player: BTreeMap<PlayerId, usize>,
    stats: StoreStats,
}

impl SnapshotStore {
    /// 空暂存区。
    pub fn new(cfg: StoreConfig) -> Self {
        Self {
            cfg,
            next_id: 1,
            staged: BTreeMap::new(),
            by_key: BTreeMap::new(),
            per_player: BTreeMap::new(),
            stats: StoreStats::default(),
        }
    }

    /// 重试首页沿用在途快照，世界推进也不打断分页。已发过末页的快照仅在版本
    /// 没变时复用，避免历史被裁剪后反复重取同一份过时快照。重试不延长期限。
    pub(crate) fn reusable(
        &self,
        player: PlayerId,
        chunk: ChunkPos,
        sub_epoch: u64,
        head: Version,
        now: u64,
    ) -> Option<SnapshotId> {
        let id = *self.by_key.get(&(player, chunk))?;
        let s = self.staged.get(&id)?;
        (s.sub_epoch == sub_epoch
            && s.version.stream_epoch == head.stream_epoch
            && (!s.finished || s.version.rev == head.rev)
            && now <= s.deadline)
            .then_some(id)
    }

    /// 暂存一份快照。同一（玩家，区块）只保留一份，新的先替换旧的再核对预算。
    /// 实体按编号排序，分页顺序因此确定。
    pub fn begin(
        &mut self,
        player: PlayerId,
        chunk: ChunkPos,
        sub_epoch: u64,
        version: Version,
        mut entities: Vec<(u64, Tracked)>,
        now: u64,
    ) -> Result<SnapshotId, Refuse> {
        entities.sort_by_key(|(id, _)| *id);
        let bytes = Self::cost(entities.len());
        if let Some(old) = self.by_key.get(&(player, chunk)).copied() {
            self.remove(old);
        }
        let mine = self.per_player.get(&player).copied().unwrap_or(0);
        if mine + bytes > self.cfg.per_player_bytes
            || self.stats.bytes + bytes > self.cfg.total_bytes
        {
            self.stats.refused += 1;
            return Err(Refuse::Budget);
        }
        let id = SnapshotId(self.next_id);
        self.next_id += 1;
        let entities: Arc<[(u64, Tracked)]> = entities.into();
        self.staged.insert(
            id,
            Staged {
                player,
                chunk,
                sub_epoch,
                version,
                entities,
                bytes,
                deadline: now.saturating_add(self.cfg.ttl_ms),
                finished: false,
            },
        );
        self.by_key.insert((player, chunk), id);
        *self.per_player.entry(player).or_default() += bytes;
        self.stats.bytes += bytes;
        self.stats.staged += 1;
        Ok(id)
    }

    /// 取一页。调用方须先用 `Subscriptions::authorize` 重新鉴权，这里再核对订阅代次。
    #[allow(clippy::too_many_arguments)]
    pub fn page(
        &mut self,
        id: SnapshotId,
        player: PlayerId,
        chunk: ChunkPos,
        sub_epoch: u64,
        offset: usize,
        max_entities: usize,
        now: u64,
    ) -> PageResult {
        let Some(s) = self.staged.get(&id) else {
            self.stats.restarts += 1;
            return PageResult::Restart;
        };
        if s.player != player || s.chunk != chunk || now > s.deadline {
            let expired = now > s.deadline && s.player == player && s.chunk == chunk;
            if expired {
                self.remove(id);
            }
            self.stats.restarts += 1;
            return PageResult::Restart;
        }
        if s.sub_epoch != sub_epoch {
            self.remove(id);
            return PageResult::NoAccess;
        }
        let end = offset
            .saturating_add(max_entities.max(1))
            .min(s.entities.len());
        let start = offset.min(end);
        let last = end >= s.entities.len();
        let page = s.entities[start..end].to_vec();
        let version = s.version;
        if last {
            // 末页发出后只再保留一小段，让丢了回复的客户端能重试同一页，之后释放配额。
            let grace = now.saturating_add(self.cfg.done_grace_ms);
            if let Some(s) = self.staged.get_mut(&id) {
                s.finished = true;
                s.deadline = s.deadline.min(grace);
            }
        }
        PageResult::Page {
            entities: page,
            next: (!last).then_some(end),
            version,
        }
    }

    /// 现在能不能再暂存一份 `count` 个实体的快照（同一玩家同一区块的旧快照会被替换，
    /// 预检时按替换后的占用算）。在复制实体之前先问，避免持着全局锁复制完才被拒绝。
    pub fn admits(&self, player: PlayerId, chunk: ChunkPos, count: usize) -> bool {
        let bytes = Self::cost(count);
        let old = self
            .by_key
            .get(&(player, chunk))
            .and_then(|id| self.staged.get(id))
            .map_or(0, |s| s.bytes);
        let mine = self.player_bytes(player) - old;
        mine + bytes <= self.cfg.per_player_bytes
            && self.stats.bytes - old + bytes <= self.cfg.total_bytes
    }

    fn cost(count: usize) -> usize {
        64 + count * std::mem::size_of::<(u64, Tracked)>()
    }

    /// 释放快照（客户端收齐后或连接断开时）。
    pub fn release(&mut self, id: SnapshotId) {
        self.remove(id);
    }

    /// 撤权：丢弃这个玩家在这个区块的暂存快照。
    pub fn drop_player_chunk(&mut self, player: PlayerId, chunk: ChunkPos) {
        if let Some(id) = self.by_key.get(&(player, chunk)).copied() {
            self.remove(id);
        }
    }

    /// 玩家离线或被全部撤权。
    pub fn drop_player(&mut self, player: PlayerId) {
        let ids: Vec<_> = self
            .staged
            .iter()
            .filter(|(_, s)| s.player == player)
            .map(|(i, _)| *i)
            .collect();
        for id in ids {
            self.remove(id);
        }
    }

    /// 区块流代次变了（卸载再建）：所有玩家该区块的暂存快照作废，续页得到 `Restart`。
    pub fn drop_chunk(&mut self, chunk: ChunkPos) {
        let ids: Vec<_> = self
            .staged
            .iter()
            .filter(|(_, s)| s.chunk == chunk)
            .map(|(i, _)| *i)
            .collect();
        for id in ids {
            self.remove(id);
        }
    }

    /// 清理过期快照，返回清理数。
    pub fn expire(&mut self, now: u64) -> usize {
        let ids: Vec<_> = self
            .staged
            .iter()
            .filter(|(_, s)| now > s.deadline)
            .map(|(i, _)| *i)
            .collect();
        for id in &ids {
            self.remove(*id);
        }
        ids.len()
    }

    /// 某玩家当前暂存字节。
    pub fn player_bytes(&self, player: PlayerId) -> usize {
        self.per_player.get(&player).copied().unwrap_or(0)
    }

    /// 当前指标。
    pub fn stats(&self) -> StoreStats {
        self.stats
    }

    fn remove(&mut self, id: SnapshotId) {
        if let Some(s) = self.staged.remove(&id) {
            self.by_key.remove(&(s.player, s.chunk));
            self.stats.bytes -= s.bytes;
            self.stats.staged -= 1;
            let left = self.per_player.entry(s.player).or_default();
            *left -= s.bytes;
            if *left == 0 {
                self.per_player.remove(&s.player);
            }
        }
    }
}
