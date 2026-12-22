//! 盘架回收的待查名单：由世界事件填入，取代逐帧核对全部盘架。

use mw_vault_site::Racks;
use mw_world::{BlockPos, WorldEvent};
use std::collections::BTreeSet;

/// 可能已经不是盘架、里面还有盘的位置。只有方块变化、区块载入或直接改盘位才会让盘失去盘架，
/// 所以平时不必逐帧核对全部盘架。没有玩家接手时一直留着，直到有人回收。
#[derive(Debug)]
pub(crate) struct Suspects {
    all: bool,
    at: BTreeSet<BlockPos>,
}

impl Default for Suspects {
    fn default() -> Self {
        Self {
            all: true,
            at: BTreeSet::new(),
        }
    }
}

impl Suspects {
    /// 下一次回收核对全部盘架。
    pub fn mark_all(&mut self) {
        self.all = true;
    }

    /// 记下事件碰到的、里面有盘的位置。
    pub fn note(&mut self, racks: &Racks, events: &[WorldEvent]) {
        if self.all {
            return;
        }
        for event in events {
            match *event {
                WorldEvent::BlockChanged { pos, .. } if racks.contains(pos) => {
                    self.at.insert(pos);
                }
                WorldEvent::ChunkLoaded(c) => self.at.extend(racks.positions_in(c)),
                _ => {}
            }
        }
    }

    /// 取走要核对的位置，按位置升序。
    pub fn take(&mut self, racks: &Racks) -> Vec<BlockPos> {
        let at = std::mem::take(&mut self.at);
        if std::mem::take(&mut self.all) {
            return racks.positions();
        }
        at.into_iter().collect()
    }
}
