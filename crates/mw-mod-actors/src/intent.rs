//! 意图：操作加可选的预期修订。

use mw_runtime::Coord;
use mw_runtime::{ActorPose, ChunkPos, Residency};

/// 生物域的操作。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Op {
    /// 在位置生成一个静止的活跃实体，编号取域内单调计数。
    Spawn {
        /// 种类的稳定名称，须在本域登记。
        kind: String,
        /// 位置（毫米）。
        pos_mm: [Coord; 3],
    },
    /// 同 `Spawn`，但覆盖该种类规格里的留存策略（宿主按场景生成临时或常驻个体）。
    SpawnWith {
        /// 种类的稳定名称，须在本域登记。
        kind: String,
        /// 位置（毫米）。
        pos_mm: [Coord; 3],
        /// 本个体的留存策略。
        residency: Residency,
    },
    /// 直接设定活跃实体的位姿（玩法包接管移动），位姿未变则不产生事件。
    SetPose {
        /// 实体编号。
        id: u64,
        /// 新位姿。
        pose: ActorPose,
    },
    /// 设定活跃实体下一次被动转向的时刻，`u64::MAX` 暂停被动游走。
    SetNextTurn {
        /// 实体编号。
        id: u64,
        /// 时刻（游戏毫秒）。
        next_turn_ms: u64,
    },
    /// 把时钟抬到 `clock_ms`，不推进也不产生事件。宿主在维度停放期间冻结生物，
    /// 恢复活动时用它跳过停放的那段时间；已不早于该时刻则什么都不做。
    Resume {
        /// 目标时钟（游戏毫秒）。
        clock_ms: u64,
    },
    /// 移除活跃实体。
    Despawn {
        /// 实体编号。
        id: u64,
    },
    /// 推进到游戏时刻 `until_ms`。已加载区块之外的活跃实体先停放（临时实体销毁），
    /// 已加载区块内的停放实体先唤醒，再仅推进 `sim_regions` 内的实体；
    /// `sim_regions` 为 `None` 时等同于 `loaded_regions`，所以任意切分结果一致。
    Advance {
        /// 目标游戏毫秒，不得早于当前时刻。
        until_ms: u64,
        /// 已加载的可见区块（决定停放与唤醒）。
        loaded_regions: Vec<ChunkPos>,
        /// 参与推进的区块；`None` 时等同于 `loaded_regions`（向后兼容旧调用）。
        sim_regions: Option<Vec<ChunkPos>>,
    },
    /// 停放区块内的实体，不改时钟。
    Park {
        /// 区块。
        region: ChunkPos,
    },
    /// 唤醒区块停放桶内的实体，不改时钟。
    Unpark {
        /// 区块。
        region: ChunkPos,
    },
}

/// 一次意图。`expect_rev` 为发起方读到的修订：`Despawn` 比对该实体，其余比对整个域。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Intent {
    /// 操作。
    pub op: Op,
    /// 预期修订，`None` 不核对。
    pub expect_rev: Option<u64>,
}

impl Intent {
    /// 不带预期修订的意图。
    pub fn new(op: Op) -> Self {
        Self {
            op,
            expect_rev: None,
        }
    }
}
