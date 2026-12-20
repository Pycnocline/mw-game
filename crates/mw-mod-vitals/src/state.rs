//! 状态表与提交。

use crate::{VitalsRec, VitalsStage};
use mw_vitals::VitalsConfig;
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Entry {
    pub(crate) rec: VitalsRec,
    pub(crate) rev: u64,
    pub(crate) updated_ms: u64,
}

/// 全体玩家的体征表：玩家号对应记录与该玩家的修订。
///
/// 配置不进存档，由宿主在构造时给定。修订只在 [`commit`] 与 [`VitalsState::insert`]
/// 中递增。
#[derive(Clone, Debug)]
pub struct VitalsState {
    pub(crate) cfg: VitalsConfig,
    pub(crate) entries: BTreeMap<u64, Entry>,
}

impl VitalsState {
    /// 空状态表。
    pub fn new(cfg: VitalsConfig) -> Self {
        Self {
            cfg,
            entries: BTreeMap::new(),
        }
    }

    /// 体征配置。
    pub fn config(&self) -> &VitalsConfig {
        &self.cfg
    }

    /// 玩家入场或整体替换其记录，修订加一（新玩家为 1），返回新修订。
    pub fn insert(&mut self, player: u64, rec: VitalsRec, now_ms: u64) -> u64 {
        let rev = self.rev(player) + 1;
        let updated_ms = now_ms;
        self.entries.insert(
            player,
            Entry {
                rec,
                rev,
                updated_ms,
            },
        );
        rev
    }

    /// 玩家离场，返回其最后的记录。
    pub fn remove(&mut self, player: u64) -> Option<VitalsRec> {
        self.entries.remove(&player).map(|e| e.rec)
    }

    /// 玩家记录。
    pub fn rec(&self, player: u64) -> Option<&VitalsRec> {
        self.entries.get(&player).map(|e| &e.rec)
    }

    /// 玩家修订，不存在为 0。
    pub fn rev(&self, player: u64) -> u64 {
        self.entries.get(&player).map_or(0, |e| e.rev)
    }

    /// 玩家最近一次被提交的游戏毫秒。
    pub fn updated_ms(&self, player: u64) -> Option<u64> {
        self.entries.get(&player).map(|e| e.updated_ms)
    }

    /// 全体玩家号，升序。
    pub fn ids(&self) -> impl Iterator<Item = u64> + '_ {
        self.entries.keys().copied()
    }

    /// 玩家数。
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// 是否没有玩家。
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

/// 提交差量。对已核对的修订不可失败：不在场的玩家被跳过，每个被写入的玩家修订加一
/// 并记下 `now_ms`。差量是绝对写入，重复提交结果相同，但修订会再加一，
/// 重放保护由修订核对负责。
pub fn commit(state: &mut VitalsState, stage: VitalsStage, now_ms: u64) {
    for (id, rec) in stage.recs {
        if let Some(e) = state.entries.get_mut(&id) {
            e.rec = rec;
            e.rev += 1;
            e.updated_ms = now_ms;
        }
    }
}
