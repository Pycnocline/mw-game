//! 掉落物清理预告、返回死亡点、个人统计。

use crate::PlayerId;
use mw_world::{BlockPos, Coord};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// 清理前提前预告的时间：30 秒。
pub const CLEANUP_NOTICE_MS: u64 = 30_000;

/// 地面上的一件掉落物。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GroundItem {
    /// 实体编号。
    pub id: u64,
    /// 若是玩家丢下的，丢下时的游戏时间（毫秒）。
    pub dropped_by_player_at: Option<u64>,
    /// 是否属于遗物箱内容。
    pub in_relic_chest: bool,
}

/// 清理推进的结果。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CleanupEvent {
    /// 没有事。
    None,
    /// 预告中，剩余整秒（向上取整）。
    Notice {
        /// 剩余秒数。
        remaining_secs: u64,
    },
    /// 开始清理这些实体。
    Sweep(Vec<u64>),
}

/// 掉落物清理：数量过多时先预告 30 秒再清。
#[derive(Debug)]
pub struct Cleanup {
    threshold: usize,
    protect_ms: u64,
    due: Option<u64>,
}

impl Cleanup {
    /// `threshold` 为“过多”的数量线、`protect_ms` 为“刚丢下”的保护时长，设计未定，由调用方给出。
    pub fn new(threshold: usize, protect_ms: u64) -> Self {
        Self {
            threshold,
            protect_ms,
            due: None,
        }
    }

    fn eligible(&self, it: &GroundItem, now_ms: u64) -> bool {
        let fresh = it
            .dropped_by_player_at
            .is_some_and(|t| now_ms.saturating_sub(t) < self.protect_ms);
        !it.in_relic_chest && !fresh
    }

    /// 推进一次：超过阈值开始预告，到点清理；数量回落则取消预告。
    pub fn update(&mut self, items: &[GroundItem], now_ms: u64) -> CleanupEvent {
        let list: Vec<u64> = items
            .iter()
            .filter(|i| self.eligible(i, now_ms))
            .map(|i| i.id)
            .collect();
        if list.len() <= self.threshold {
            self.due = None;
            return CleanupEvent::None;
        }
        let due = *self
            .due
            .get_or_insert(now_ms.saturating_add(CLEANUP_NOTICE_MS));
        if now_ms >= due {
            self.due = None;
            return CleanupEvent::Sweep(list);
        }
        CleanupEvent::Notice {
            remaining_secs: (due - now_ms).div_ceil(1000),
        }
    }
}

/// 死亡点记录：看到遗物箱位置，设一次性路标，不提供传送。
#[derive(Default, Debug)]
pub struct DeathReturn {
    chests: BTreeMap<PlayerId, [Coord; 3]>,
    marked: BTreeSet<PlayerId>,
}

impl DeathReturn {
    /// 空记录。
    pub fn new() -> Self {
        Self::default()
    }

    /// 玩家死亡，遗物箱落在 `chest`；新的死亡覆盖旧记录并重置路标次数。
    pub fn on_death(&mut self, p: PlayerId, chest: BlockPos) {
        self.chests.insert(p, [chest.x, chest.y, chest.z]);
        self.marked.remove(&p);
    }

    /// 遗物箱位置。
    pub fn relic_chest(&self, p: PlayerId) -> Option<BlockPos> {
        self.chests.get(&p).map(|c| BlockPos::new(c[0], c[1], c[2]))
    }

    /// 设一次性路标：每次死亡只能设一次，返回路标位置。
    pub fn set_waypoint(&mut self, p: PlayerId) -> Option<BlockPos> {
        let at = self.relic_chest(p)?;
        self.marked.insert(p).then_some(at)
    }

    /// 遗物箱已取空或消失，清掉记录。
    pub fn on_recovered(&mut self, p: PlayerId) {
        self.chests.remove(&p);
        self.marked.remove(&p);
    }
}

/// 个人统计：只读，随存档保存。
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlayerStats {
    play_ms: u64,
    distance_blocks: u64,
    kills: BTreeMap<String, u64>,
    blocks_placed: u64,
}

impl PlayerStats {
    /// 全零。
    pub fn new() -> Self {
        Self::default()
    }

    /// 累计游玩时间（游戏时间毫秒）。
    pub fn add_play_ms(&mut self, ms: u64) {
        self.play_ms = self.play_ms.saturating_add(ms);
    }

    /// 累计走过的距离（整格）。
    pub fn add_distance(&mut self, blocks: u64) {
        self.distance_blocks = self.distance_blocks.saturating_add(blocks);
    }

    /// 击败一只某类生物。
    pub fn add_kill(&mut self, kind: &str) {
        let n = self.kills.entry(kind.to_owned()).or_default();
        *n = n.saturating_add(1);
    }

    /// 建造一个方块。
    pub fn add_block_placed(&mut self) {
        self.blocks_placed = self.blocks_placed.saturating_add(1);
    }

    /// 游玩毫秒。
    pub fn play_ms(&self) -> u64 {
        self.play_ms
    }

    /// 走过的格数。
    pub fn distance_blocks(&self) -> u64 {
        self.distance_blocks
    }

    /// 某类生物的击败数。
    pub fn kills(&self, kind: &str) -> u64 {
        self.kills.get(kind).copied().unwrap_or(0)
    }

    /// 建造的方块数。
    pub fn blocks_placed(&self) -> u64 {
        self.blocks_placed
    }

    /// 存档字节。
    pub fn to_bytes(&self) -> Vec<u8> {
        serde_json::to_vec(&(1u8, self)).expect("finite stats")
    }

    /// 读档，版本不对或数据损坏返回错误。
    pub fn from_bytes(b: &[u8]) -> Result<Self, String> {
        let (v, s): (u8, Self) = serde_json::from_slice(b).map_err(|e| e.to_string())?;
        if v != 1 {
            return Err("unknown stats version".into());
        }
        Ok(s)
    }
}
