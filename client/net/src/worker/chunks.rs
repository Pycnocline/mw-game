//! 区块拉取的冷却分类与在途快照防误撤权。排队和由近到远在后台下载任务里（`fetcher`）。

use super::{Worker, CHUNK_COOLDOWN};
use crate::SessionEvent;
use mw_network::sync::View;
use mw_network::RequestError;
use mw_world::ChunkPos;
use std::collections::BTreeSet;
use std::time::{Duration, Instant};

/// 区块拉取失败的冷却原因，用于区分可随玩家移动立即解除的拒绝冷却。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum CooldownKind {
    Busy,
    Rejected,
    Unreadable,
    Other,
}

pub(super) fn feet_chunk(feet: [f32; 3]) -> ChunkPos {
    let [x, y, z] = feet.map(|f| (f.floor() as i32).div_euclid(mw_world::CHUNK_SIZE));
    ChunkPos::new(x, y, z)
}

impl Worker {
    pub(super) fn update_server_chunk_center(&mut self, feet: [f32; 3]) {
        if !feet.iter().all(|f| f.is_finite()) {
            return;
        }
        let next = feet_chunk(feet);
        if self.server_chunk_center != Some(next) {
            self.server_chunk_center = Some(next);
            self.clear_rejected_cooldowns();
            if let Some(fetcher) = &self.fetcher {
                let _ = fetcher.ask.send(super::fetcher::Ask::ServerCenter(next));
            }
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
