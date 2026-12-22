//! 增量重建的记账：哪些件要重新找两端。
//!
//! 一个件只看两格：宿主格和它那一面对着的格。变化落在这两格、所在区块载入、或件本身改了设置，
//! 才重新接它；别处的变化（比如旁边报警灯换外观）不碰它。联柜器这类合成端点要看一片范围，
//! 所以只要面件附近有变化就一起重接。

use super::cfg::STEP;
use super::{Covers, FACES};
use crate::site::containers::ChestAccess;
use mw_world::{BlockPos, ChunkPos, World, WorldEvent};
use std::collections::BTreeSet;

pub(super) type Key = (BlockPos, u8);

#[derive(Default)]
pub(super) struct Pending {
    /// 要重新接的件，可能含刚取下的。
    pub(super) keys: BTreeSet<Key>,
    /// 方块变过的宿主格，重建时确认宿主还在不在。
    pub(super) hosts: BTreeSet<BlockPos>,
    /// 新载入、还没找过件的区块。
    chunks: BTreeSet<ChunkPos>,
    /// 有一端是合成端点的件。
    collective: BTreeSet<Key>,
    pub(super) dirty: bool,
}

impl Pending {
    pub(super) fn key(&mut self, key: Key) {
        self.keys.insert(key);
        self.dirty = true;
    }

    /// 这一轮要重建的件涉及的宿主格。
    pub(super) fn cells(&self) -> BTreeSet<BlockPos> {
        self.keys.iter().map(|k| k.0).collect()
    }

    pub(super) fn clear(&mut self) {
        self.keys.clear();
        self.hosts.clear();
        self.dirty = false;
    }
}

fn other_end(key: Key) -> BlockPos {
    key.0.offset(STEP[usize::from(key.1)])
}

impl Covers {
    /// 世界事件：记下两端落在变化格上的件，区块载入则记下区块。
    pub fn note(&mut self, events: &[WorldEvent]) {
        for event in events {
            match *event {
                WorldEvent::BlockChanged { pos, .. } => self.note_cell(pos),
                WorldEvent::ChunkLoaded(c) if !self.cfg.is_empty() => {
                    self.pending.chunks.insert(c);
                    self.pending.dirty = true;
                }
                _ => {}
            }
        }
    }

    /// 全部件记为待重建，对照增量结果用。
    pub fn invalidate(&mut self) {
        let keys: Vec<Key> = self.cfg.keys().copied().collect();
        for key in keys {
            self.pending.key(key);
        }
    }

    fn note_cell(&mut self, pos: BlockPos) {
        if self.faces.is_empty() {
            return;
        }
        if let Some(&mask) = self.faces.get(&pos) {
            self.pending.hosts.insert(pos);
            for face in (0..FACES).filter(|f| mask & (1 << f) != 0) {
                self.pending.key((pos, face));
            }
        }
        for (face, step) in (0..FACES).zip(STEP) {
            // 面 `face` 朝向 `pos` 的件，宿主在反方向。
            let host = pos.offset(step.map(|v| -v));
            if self.faces.get(&host).is_some_and(|m| m & (1 << face) != 0) {
                self.pending.key((host, face));
            }
            if !self.pending.dirty && self.faces.contains_key(&pos.offset(step)) {
                self.pending.dirty = true;
            }
        }
    }

    /// 把载入的区块和合成端点换算成要重建的件。
    pub(super) fn resolve_pending<C: ChestAccess>(&mut self, world: &World, chests: &C) {
        let chunks = std::mem::take(&mut self.pending.chunks);
        if !chunks.is_empty() {
            for &key in self.cfg.keys() {
                if chunks.contains(&key.0.chunk()) || chunks.contains(&other_end(key).chunk()) {
                    self.pending.keys.insert(key);
                }
            }
        }
        self.pending.keys.extend(&self.pending.collective);
        for &key in &self.pending.keys {
            let collective = self.cfg.contains_key(&key)
                && (chests.is_collective(world, key.0)
                    || chests.is_collective(world, other_end(key)));
            if collective {
                self.pending.collective.insert(key);
            } else {
                self.pending.collective.remove(&key);
            }
        }
    }
}
