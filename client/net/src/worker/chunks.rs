//! 客户端联机待拉取区块队列、冷却分类与在途快照防误撤权。

use super::{Worker, CHUNK_COOLDOWN};
use crate::SessionEvent;
use mw_network::sync::View;
use mw_network::RequestError;
use mw_world::ChunkPos;
use std::collections::BTreeSet;
use std::time::{Duration, Instant};

pub(super) const MAX_PENDING_CHUNKS: usize = 512;
pub(super) const FETCH_BATCH: usize = 16;
pub(super) const IDLE_REFRESH_CAP: usize = 16;
pub(super) const BUSY_REFRESH_CAP: usize = 4;

/// 区块拉取失败的冷却原因，用于区分可随玩家移动立即解除的拒绝冷却。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum CooldownKind {
    Busy,
    Rejected,
    Unreadable,
}

/// 按距玩家最新区块中心由近到远维护的有界去重待拉取集合。
///
/// 队列满时只淘汰最远项，更远的外围请求绝不会挤掉近处缺块。
#[derive(Default)]
pub(super) struct PendingChunks {
    entries: BTreeSet<ChunkPos>,
    cached_center: Option<ChunkPos>,
    farthest: Option<(i64, ChunkPos)>,
}

impl PendingChunks {
    pub(super) fn clear(&mut self) {
        self.entries.clear();
        self.farthest = None;
    }

    #[cfg(test)]
    pub(super) fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    #[cfg(test)]
    pub(super) fn len(&self) -> usize {
        self.entries.len()
    }

    #[cfg(test)]
    pub(super) fn contains(&self, pos: &ChunkPos) -> bool {
        self.entries.contains(pos)
    }

    pub(super) fn iter(&self) -> impl Iterator<Item = &ChunkPos> {
        self.entries.iter()
    }

    fn sync_center(&mut self, center: Option<ChunkPos>) -> ChunkPos {
        if self.cached_center != center {
            self.cached_center = center;
            self.farthest = None;
        }
        center.unwrap_or(ChunkPos::new(0, 0, 0))
    }

    pub(super) fn insert(&mut self, pos: ChunkPos, center: Option<ChunkPos>) -> bool {
        let origin = self.sync_center(center);
        if self.entries.contains(&pos) {
            return false;
        }
        if self.entries.len() < MAX_PENDING_CHUNKS {
            self.entries.insert(pos);
            self.farthest = None;
            return true;
        }
        let far = *self.farthest.get_or_insert_with(|| {
            self.entries
                .iter()
                .copied()
                .map(|p| (dist_sq(p, origin), p))
                .max()
                .expect("non-empty pending chunks")
        });
        let incoming = (dist_sq(pos, origin), pos);
        if incoming >= far {
            return false;
        }
        self.entries.remove(&far.1);
        self.entries.insert(pos);
        self.farthest = None;
        true
    }

    pub(super) fn pop_nearest(&mut self, center: Option<ChunkPos>) -> Option<ChunkPos> {
        let origin = self.sync_center(center);
        let (_, nearest) = self
            .entries
            .iter()
            .copied()
            .map(|p| (dist_sq(p, origin), p))
            .min()?;
        self.entries.remove(&nearest);
        if self.farthest.is_some_and(|(_, p)| p == nearest) {
            self.farthest = None;
        }
        Some(nearest)
    }
}

pub(super) fn feet_chunk(feet: [f32; 3]) -> ChunkPos {
    let [x, y, z] = feet.map(|f| (f.floor() as i32).div_euclid(mw_world::CHUNK_SIZE));
    ChunkPos::new(x, y, z)
}

fn dist_sq(a: ChunkPos, b: ChunkPos) -> i64 {
    let (dx, dy, dz) = (
        i64::from(a.x) - i64::from(b.x),
        i64::from(a.y) - i64::from(b.y),
        i64::from(a.z) - i64::from(b.z),
    );
    dx * dx + dy * dy + dz * dz
}

impl Worker {
    pub(super) fn sync_chunk_center(&mut self) {
        let feet = self.presence.pose.as_ref().and_then(|p| {
            let (serial, pose) = *p.borrow();
            pose.filter(|_| serial == self.presence.spawn_serial)
                .map(|pose| pose.feet)
        });
        if let Some(feet) = feet {
            self.update_chunk_center(feet);
        }
    }

    pub(super) fn update_chunk_center(&mut self, feet: [f32; 3]) {
        if !feet.iter().all(|f| f.is_finite()) {
            return;
        }
        let next = feet_chunk(feet);
        if self.chunk_center != Some(next) {
            self.chunk_center = Some(next);
            self.clear_rejected_cooldowns();
        }
    }

    pub(super) fn update_server_chunk_center(&mut self, feet: [f32; 3]) {
        if !feet.iter().all(|f| f.is_finite()) {
            return;
        }
        let next = feet_chunk(feet);
        if self.server_chunk_center != Some(next) {
            self.server_chunk_center = Some(next);
            self.clear_rejected_cooldowns();
        }
    }

    fn clear_rejected_cooldowns(&mut self) {
        self.cooldowns
            .retain(|_, (_, kind)| *kind != CooldownKind::Rejected);
    }

    pub(super) fn is_cooled_down(&self, pos: ChunkPos, now: Instant) -> bool {
        self.cooldowns
            .get(&pos)
            .is_some_and(|&(until, _)| now < until)
    }

    pub(super) fn record_chunk_cooldown(&mut self, pos: ChunkPos, code: Option<RequestError>) {
        let (delay, kind) = match code {
            Some(RequestError::Busy | RequestError::Timeout) => {
                (Duration::from_millis(250), CooldownKind::Busy)
            }
            Some(RequestError::TerrainUnreadable) => {
                (Duration::from_secs(30), CooldownKind::Unreadable)
            }
            _ => (CHUNK_COOLDOWN, CooldownKind::Rejected),
        };
        self.cooldowns.insert(pos, (Instant::now() + delay, kind));
    }

    fn skip_request(&self, pos: ChunkPos, now: Instant) -> bool {
        self.is_cooled_down(pos, now)
            || self.pending_installs.contains_key(&pos)
            || (self.loaded.contains(&pos) && self.views.contains_key(&pos))
    }

    pub(super) fn enqueue_chunk_request(&mut self, pos: ChunkPos, now: Instant) -> bool {
        if self.skip_request(pos, now) {
            return false;
        }
        self.pending_chunks.insert(pos, self.chunk_center)
    }

    pub(super) fn pop_next_pending(&mut self, now: Instant) -> Option<ChunkPos> {
        while let Some(pos) = self.pending_chunks.pop_nearest(self.chunk_center) {
            if !self.skip_request(pos, now) {
                return Some(pos);
            }
        }
        None
    }

    pub(super) fn has_ready_pending(&self, now: Instant) -> bool {
        self.pending_chunks
            .iter()
            .any(|&pos| !self.skip_request(pos, now))
    }

    pub(super) fn emit_chunk_updated(&mut self, pos: ChunkPos, view: &View) {
        let scene = view.scene();
        self.source.set_water_tones(pos, scene.tones);
        self.source.insert_cached(pos, &scene.chunk);
        self.chunk_update_seq = self.chunk_update_seq.wrapping_add(1);
        self.pending_installs.insert(pos, self.chunk_update_seq);
        self.emit(SessionEvent::ChunkUpdated {
            pos,
            revision: scene.revision,
            chunk: scene.chunk.clone(),
            drops: view.drops().collect(),
            spectacles: view.spectacles().collect(),
        });
    }

    pub(super) fn apply_loaded_chunks(&mut self, chunks: Vec<ChunkPos>, ack_seq: u64) {
        self.pending_installs.retain(|_, seq| *seq > ack_seq);
        let mut next: BTreeSet<ChunkPos> = chunks.into_iter().collect();
        // 尚未被主线程 poll_events() 消费的 ChunkUpdated 仍视为在途已加载，
        // 避免滞后的 SetLoadedChunks 快照把刚发出的区块误撤权。
        for &pos in self.pending_installs.keys() {
            next.insert(pos);
        }
        let old = std::mem::replace(&mut self.loaded, next);
        for pos in old.difference(&self.loaded).copied().collect::<Vec<_>>() {
            self.invalidate_scene(pos);
        }
    }
}
