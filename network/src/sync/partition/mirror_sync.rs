//! 客户端的快照暂存、原子安装与撤权清理。
//!
//! 每个区块有三种状态：未同步（没有快照）、收快照中（暂存区）、已同步（订阅代次、流代次、修订号）。
//! 增量帧只在已同步且代次都对得上时才应用；撤权后记下撤销代次，此后订阅代次不大于它的迟到
//! 快照页和增量一律丢弃，重新授权得到更大的代次后必须重新取完整快照。

use super::event::Event;
use super::mirror::{Mirror, Tracked};
use mw_world::ChunkPos;
use std::collections::BTreeMap;

/// 一个区块已同步到的位置。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Synced {
    /// 订阅代次。
    pub sub_epoch: u64,
    /// 区块流代次。
    pub stream_epoch: u64,
    /// 已应用到的区块修订号。
    pub rev: u64,
}

/// 一份快照的身份：订阅代次、快照版本（流代次与修订号）和服务端给的句柄。
/// 每一页都必须带着同一个身份，对不上的页（比如被另一份快照取代之后迟到的旧页）整页丢弃。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SnapKey {
    /// 订阅代次。
    pub sub_epoch: u64,
    /// 快照版本的流代次。
    pub stream_epoch: u64,
    /// 快照版本的修订号。
    pub rev: u64,
    /// 服务端的快照句柄；单页快照不暂存，句柄为 0。
    pub snapshot: u64,
}

#[derive(Debug)]
struct Staging {
    key: SnapKey,
    entities: Vec<(u64, Tracked)>,
}

/// 各区块的同步状态，由 `Mirror` 持有。
#[derive(Debug, Default)]
pub struct SyncState {
    synced: BTreeMap<ChunkPos, Synced>,
    staging: BTreeMap<ChunkPos, Staging>,
    revoked: BTreeMap<ChunkPos, u64>,
}

/// 暂存一页的结果。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    /// 已接收（含重复页：偏移落在已收部分，按幂等忽略）。
    Ok,
    /// 订阅代次已被撤销或没有暂存区：丢弃。
    Dropped,
    /// 偏移超前于已收部分，说明漏页：丢弃暂存重来。
    Gap,
}

impl Mirror {
    /// 区块当前的同步位置。
    pub fn synced(&self, chunk: ChunkPos) -> Option<Synced> {
        self.sync.synced.get(&chunk).copied()
    }

    /// 开始接收区块快照。订阅代次不大于撤销代次时拒绝（迟到的旧快照）。
    /// 同一区块已有暂存时先丢弃，旧的已同步状态保留，直到新快照收齐。
    pub fn begin_snapshot(&mut self, chunk: ChunkPos, key: SnapKey) -> bool {
        if self
            .sync
            .revoked
            .get(&chunk)
            .is_some_and(|&r| key.sub_epoch <= r)
        {
            return false;
        }
        self.sync.staging.insert(
            chunk,
            Staging {
                key,
                entities: Vec::new(),
            },
        );
        true
    }

    /// 暂存一页。`offset` 是本页第一个实体在快照里的位置，用来识别重复页与漏页。
    /// 身份与正在接收的快照不一致（被取代的旧快照迟到的页）时丢弃，不改动已有暂存。
    pub fn stage_page(
        &mut self,
        chunk: ChunkPos,
        key: SnapKey,
        offset: usize,
        page: &[(u64, Tracked)],
    ) -> Stage {
        if self
            .sync
            .revoked
            .get(&chunk)
            .is_some_and(|&r| key.sub_epoch <= r)
        {
            self.sync.staging.remove(&chunk);
            return Stage::Dropped;
        }
        let Some(st) = self.sync.staging.get_mut(&chunk).filter(|s| s.key == key) else {
            return Stage::Dropped;
        };
        let have = st.entities.len();
        if offset > have {
            self.sync.staging.remove(&chunk);
            return Stage::Gap;
        }
        let skip = (have - offset).min(page.len());
        st.entities.extend_from_slice(&page[skip..]);
        Stage::Ok
    }

    /// 收到 `Restart`：丢弃暂存，保留原有已同步状态。
    pub fn abandon_snapshot(&mut self, chunk: ChunkPos) {
        self.sync.staging.remove(&chunk);
    }

    /// 快照收齐后原子安装：一次性替换该区块的全部实体，中途失败不会改动旧状态。
    /// 快照里的实体按出生规则合并，不会覆盖其他区块上更新的记录。`key` 必须与暂存的身份一致。
    pub fn install_snapshot(&mut self, chunk: ChunkPos, key: SnapKey) -> bool {
        if self
            .sync
            .revoked
            .get(&chunk)
            .is_some_and(|&r| key.sub_epoch <= r)
        {
            self.sync.staging.remove(&chunk);
            return false;
        }
        let Some(st) = self.sync.staging.remove(&chunk).filter(|s| s.key == key) else {
            return false;
        };
        self.entities.retain(|_, t| t.chunk != chunk);
        for (id, t) in st.entities {
            if self.spawn_allowed(id, t.seq) {
                self.forget_gone(id);
                self.entities.insert(id, t);
            }
        }
        self.sync.synced.insert(
            chunk,
            Synced {
                sub_epoch: key.sub_epoch,
                stream_epoch: key.stream_epoch,
                rev: key.rev,
            },
        );
        true
    }

    /// 应用一个区块的增量帧：必须已同步、订阅代次与流代次都对得上、且正好接在当前修订号之后。
    /// 返回是否应用。对不上时调用方应重新请求（得到快照或 `NoAccess`）。
    pub fn apply_frame(
        &mut self,
        chunk: ChunkPos,
        sub_epoch: u64,
        stream_epoch: u64,
        rev: u64,
        events: &[Event],
    ) -> bool {
        let Some(s) = self.sync.synced.get(&chunk).copied() else {
            return false;
        };
        if s.sub_epoch != sub_epoch || s.stream_epoch != stream_epoch || rev != s.rev + 1 {
            return false;
        }
        for e in events {
            self.apply(e);
        }
        self.sync.synced.get_mut(&chunk).expect("checked").rev = rev;
        true
    }

    /// 增量对不上（不连续、代次变了）：忘掉该区块的同步位置，下次请求从完整快照重新开始。
    /// 已有实体保留到新快照安装为止，这样画面不会闪空。
    pub fn reset_sync(&mut self, chunk: ChunkPos) {
        self.sync.synced.remove(&chunk);
        self.sync.staging.remove(&chunk);
    }

    /// 主动离开视野并清理本地状态。调用方负责丢弃离开前尚在途的回复。
    pub(crate) fn leave(&mut self, chunk: ChunkPos) {
        self.entities.retain(|_, t| t.chunk != chunk);
        self.sync.revoked.remove(&chunk);
        self.reset_sync(chunk);
    }

    /// 收到 `NoAccess`：清掉该区块的全部实体和同步状态，记下撤销代次。
    /// `sub_epoch` 是客户端发出请求时持有的代次；此后不大于它的迟到数据都被丢弃。
    pub fn no_access(&mut self, chunk: ChunkPos, sub_epoch: u64) {
        let r = self.sync.revoked.entry(chunk).or_insert(0);
        *r = (*r).max(sub_epoch);
        self.entities.retain(|_, t| t.chunk != chunk);
        self.sync.synced.remove(&chunk);
        self.sync.staging.remove(&chunk);
    }
}
