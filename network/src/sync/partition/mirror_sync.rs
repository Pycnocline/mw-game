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

impl SnapKey {
    fn position(self) -> Synced {
        Synced {
            sub_epoch: self.sub_epoch,
            stream_epoch: self.stream_epoch,
            rev: self.rev,
        }
    }

    // 订阅代次与区块的流分别推进。只有换流时修订号才可以从零开始。
    fn behind(self, other: Synced) -> bool {
        self.sub_epoch < other.sub_epoch
            || (self.stream_epoch, self.rev) < (other.stream_epoch, other.rev)
    }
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

    fn stale_snapshot(&self, chunk: ChunkPos, key: SnapKey) -> bool {
        self.sync
            .revoked
            .get(&chunk)
            .is_some_and(|&r| key.sub_epoch <= r)
            || self.synced(chunk).is_some_and(|s| key.behind(s))
    }

    /// 只接收未被撤销、且不落后于已安装和正在收取版本的快照。重复首包保留已收页。
    pub fn begin_snapshot(&mut self, chunk: ChunkPos, key: SnapKey) -> bool {
        if self.stale_snapshot(chunk, key) {
            return false;
        }
        if let Some(st) = self.sync.staging.get(&chunk) {
            if st.key == key {
                return true;
            }
            if key.behind(st.key.position()) {
                return false;
            }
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
        if self.stale_snapshot(chunk, key) {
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
        // 先比对身份再取走，另一份快照的迟到末页不能丢掉正在收的暂存。
        if self.sync.staging.get(&chunk).map(|st| st.key) != Some(key) {
            return false;
        }
        let st = self.sync.staging.remove(&chunk).expect("checked");
        // 分页期间也可能收到了更晚的增量，必须在清理旧实体前复核。
        if self.stale_snapshot(chunk, key) {
            return false;
        }
        self.entities.retain(|_, t| t.chunk != chunk);
        for (id, t) in st.entities {
            if self.spawn_allowed(id, t.seq) {
                self.forget_gone(id);
                self.entities.insert(id, t);
            }
        }
        self.sync.synced.insert(chunk, key.position());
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

    /// 收到 `NoAccess` 时清理对应代次及更早的状态，重新授权后的实体与暂存分别保留。
    /// 首次请求代次为 0，由调用方先核对回复次序，确认后清理整个区块。
    pub fn no_access(&mut self, chunk: ChunkPos, sub_epoch: u64) {
        let r = self.sync.revoked.entry(chunk).or_insert(0);
        *r = (*r).max(sub_epoch);
        if sub_epoch == 0 || self.synced(chunk).is_none_or(|s| s.sub_epoch <= sub_epoch) {
            self.entities.retain(|_, t| t.chunk != chunk);
            self.sync.synced.remove(&chunk);
        }
        if self
            .sync
            .staging
            .get(&chunk)
            .is_some_and(|s| sub_epoch == 0 || s.key.sub_epoch <= sub_epoch)
        {
            self.sync.staging.remove(&chunk);
        }
    }
}
