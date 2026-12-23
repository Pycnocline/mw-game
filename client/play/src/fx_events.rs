//! 统一表现事件：挖掘、破坏、放置、爆炸、入水出水、水下气泡、进食、受伤死亡与远端破坏差分。
//!
//! 只读结果打包成 `FrameOutput::fx_events`，供音效与粒子系统共用，避免两处重复做状态差分。

mod collect;
#[cfg(test)]
mod tests;

use crate::booms::Boom;
use mw_player::MiningEvent;
use mw_world::{BlockId, BlockPos};
use std::collections::VecDeque;

/// 远端方块破坏事件最大缓存数。
const MAX_REMOTE_BREAKS: usize = 64;
/// 本地已预测破坏坐标缓存数（用于去重远端确认差分）。
const MAX_LOCAL_BREAKS: usize = 32;

/// 一条本帧表现事件，音效和粒子都从这里读取。
#[derive(Clone, Debug, PartialEq)]
pub enum FxEvent {
    /// 挖掘进行中。
    DigProgress {
        /// 世界坐标（格中心）。
        at: [f32; 3],
        /// 方块标识（若仍在世界内）。
        block: Option<BlockId>,
        /// 方块贴图槽位（用于碎屑）。
        tile: Option<u16>,
        /// 方块注册名（用于音效材质归类）。
        name: String,
        /// 进度 `0..=1`。
        progress: f32,
    },
    /// 方块被破坏（本地、载具/大环空间或远端其他玩家）。
    BlockBreak {
        /// 世界坐标（格中心）。
        at: [f32; 3],
        /// 方块标识。
        block: Option<BlockId>,
        /// 方块贴图槽位（用于碎屑）。
        tile: Option<u16>,
        /// 方块注册名（用于音效材质归类）。
        name: String,
    },
    /// 方块被放置。
    BlockPlace {
        /// 世界坐标（格中心）。
        at: [f32; 3],
        /// 方块标识。
        block: Option<BlockId>,
        /// 方块贴图槽位（用于微尘）。
        tile: Option<u16>,
        /// 方块注册名（用于音效材质归类）。
        name: String,
    },
    /// 爆炸。
    Boom {
        /// 合并后的爆炸数据。里面有一串位置，装在盒子里，别的事件才不跟着变大。
        boom: Box<Boom>,
    },
    /// 玩家进入液体。
    WaterEnter {
        /// 世界坐标（玩家胸口/眼部附近）。
        at: [f32; 3],
        /// 入水速度绝对值。
        speed: f32,
    },
    /// 玩家离开液体。
    WaterExit {
        /// 世界坐标。
        at: [f32; 3],
    },
    /// 头部在水下，口鼻处冒气泡。
    UnderwaterBubble {
        /// 口鼻世界坐标。
        at: [f32; 3],
    },
    /// 进食过程中掉落食物碎屑。
    EatingCrumb {
        /// 嘴前世界坐标。
        at: [f32; 3],
        /// 食物物品键（如 `base:bread`）。
        item_key: String,
        /// 可选的贴图槽位（方块或图标）。
        tile: Option<u16>,
    },
    /// 进食完成。
    EatFinish {
        /// 嘴前世界坐标。
        at: [f32; 3],
        /// 食物物品键。
        item_key: String,
        /// 可选的贴图槽位。
        tile: Option<u16>,
    },
    /// 玩家受伤。
    Hurt {
        /// 玩家位置。
        at: [f32; 3],
    },
    /// 玩家死亡。
    Death {
        /// 玩家位置。
        at: [f32; 3],
    },
    /// 生物受击（预留给受击同步接入）。
    ActorHit {
        /// 受击世界坐标。
        at: [f32; 3],
    },
    /// 生物死亡（预留给死亡同步接入）。
    ActorDeath {
        /// 死亡世界坐标。
        at: [f32; 3],
    },
}

/// 跨帧去重与事件采集状态，仅服务表现层，不进入存档或模拟状态。
#[derive(Default)]
pub(crate) struct FxState {
    boom_seen: u64,
    last_health: Option<u32>,
    last_eating: f32,
    last_eating_key: Option<String>,
    last_mining: Option<(BlockPos, BlockId)>,
    remote_breaks: VecDeque<([i32; 3], BlockId)>,
    local_breaks: VecDeque<[i32; 3]>,
    queued: Vec<FxEvent>,
}

impl FxState {
    pub(crate) fn note_local_break(&mut self, cell: [i32; 3]) {
        self.local_breaks.push_back(cell);
        if self.local_breaks.len() > MAX_LOCAL_BREAKS {
            self.local_breaks.pop_front();
        }
    }

    pub(crate) fn note_remote_break(&mut self, cell: [i32; 3], block: BlockId) {
        if let Some(pos) = self.local_breaks.iter().position(|c| *c == cell) {
            self.local_breaks.remove(pos);
            return;
        }
        self.remote_breaks.push_back((cell, block));
        if self.remote_breaks.len() > MAX_REMOTE_BREAKS {
            self.remote_breaks.pop_front();
        }
    }

    pub(crate) fn push(&mut self, event: FxEvent) {
        self.queued.push(event);
    }
}

/// 本帧收集表现事件时传入的只读上下文。
pub(crate) struct FxInputs<'a> {
    pub mining: MiningEvent,
    pub pre_break: Option<(BlockPos, BlockId)>,
    pub placed: Option<BlockPos>,
    pub space_cue: Option<crate::spaces::SpaceBlockCue>,
    pub entered_liquid: bool,
    pub left_liquid: bool,
    pub died: bool,
    pub camera: &'a mw_player::Camera,
}
