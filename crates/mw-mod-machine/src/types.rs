//! 加工机器接线模块的公开配置、诊断模型与跨线程只读快照。

use mw_machine::{Block, FurnaceBlock, Mode, Recipe, Status};
use mw_power::{Power, Wait};
use mw_world::BlockPos;
use std::borrow::Cow;

/// 电网供电分配策略选择。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AllocStrategy {
    /// 按负载顺次分配整批功率。
    #[default]
    Flow,
    /// 在整批分配的基础上优化线路与容量复用。
    Opt,
}

/// 接入接线系统的一条简化物品配方定义。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecipeSpec {
    /// 配方唯一数字标识。
    pub id: u32,
    /// 稳定可读名称。
    pub name: String,
    /// 最低机器与电网等级要求。
    pub min_tier: u8,
    /// 每批消耗的 `(物品编号, 数量)`。
    pub inputs: Vec<(u32, u32)>,
    /// 每批产出的 `(物品编号, 数量)`。
    pub outputs: Vec<(u32, u32)>,
    /// 标准模式耗时，单位毫秒。
    pub duration_ms: u64,
    /// 运行功率，单位/秒。
    pub power: Power,
}

impl RecipeSpec {
    /// 转换为核心规则库 [`Recipe`]。
    pub fn to_recipe(&self) -> Recipe {
        Recipe {
            id: self.id,
            min_tier: self.min_tier,
            inputs: self.inputs.clone(),
            outputs: self.outputs.clone(),
            fluids: Default::default(),
            modes: vec![Mode {
                duration_ms: self.duration_ms.max(1),
                power: self.power,
            }],
        }
    }
}

/// 单台加工机器的只读运行摘要与阻塞诊断。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MachineDiag {
    /// 方块位置。
    pub pos: BlockPos,
    /// 机器等级。
    pub tier: u8,
    /// 正在执行的批次数。
    pub running_batches: usize,
    /// 最早开工且尚未完成的批次已加工时长，停电时保持原值。
    pub progress_ms: Option<u64>,
    /// 按当前恒定供电、库存和预留空间可证明的全部完工时刻，不含运输。
    pub eta_ms: Option<u64>,
    /// 订单剩余未开始批次数。
    pub remaining_batches: u64,
    /// 累计耗能，单位毫单位。
    pub energy_used: u64,
    /// 因缺料、满仓或未下单导致的静态阻塞原因。
    pub blocked: Option<String>,
    /// 正在跑批但供电不足时的等待诊断。
    pub wait: Cow<'static, str>,
    /// 输入槽总物品数。
    pub input_total: u64,
    /// 输出槽总物品数。
    pub output_total: u64,
}

/// 单座高温熔炉的只读运行摘要。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FurnaceDiag {
    /// 方块位置。
    pub pos: BlockPos,
    /// 当前整度温度。
    pub temp_deg: u32,
    /// 累计完成批次数。
    pub delivered: u64,
    /// 当前正在运行的工位数。
    pub running: usize,
    /// 剩余耐火砖数量。
    pub bricks: u32,
    /// 阻塞原因。
    pub blocked: Option<String>,
    /// 累计耗能，单位毫单位。
    pub energy_used: u64,
    /// 已订购、还在等矿石或出料口空间的批数（冶炼结构的物料模式，其余为 0）。
    pub queued: u64,
    /// 已取矿、交给炉子的在制批数（物料模式，其余为 0）。
    pub loaded: u64,
}

/// 单个自然冷却架的只读摘要。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RackDiag {
    /// 方块位置。
    pub pos: BlockPos,
    /// 当前冷却中的件数。
    pub cooling: usize,
    /// 已冷却完成待取出的件数。
    pub cooled: u32,
}

/// 可跨线程读取的加工机器模块只读快照。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MachineSnapshot {
    /// 已推进的游戏毫秒。
    pub now_ms: u64,
    /// 当前电网可用出力，单位/秒。
    pub power_available: u64,
    /// 外部供电快照记录的已分配总功率，或本地供电额，单位/秒。
    pub power_granted: u64,
    /// 来自结构系统的已成形多方块数量。
    pub structures_formed: usize,
    /// 来自结构系统的追踪控制器数量。
    pub structures_tracked: usize,
    /// 所有机器与熔炉累计消耗的总能量，单位毫单位。
    pub total_energy: u64,
    /// 各加工机器诊断，按方块坐标排序。
    pub machines: Vec<MachineDiag>,
    /// 各熔炉诊断，按方块坐标排序。
    pub furnaces: Vec<FurnaceDiag>,
    /// 各冷却架诊断，按方块坐标排序。
    pub racks: Vec<RackDiag>,
}

pub(crate) fn status_diag(status: Status) -> (Option<String>, Cow<'static, str>) {
    match status {
        Status::Running => (None, Cow::Borrowed("none")),
        Status::Paused(wait) => (None, format_wait(wait)),
        Status::Idle(block) => (Some(format_block(block)), Cow::Borrowed("none")),
    }
}

pub(crate) fn format_block(block: Block) -> String {
    match block {
        Block::NoOrder => "no_order".to_string(),
        Block::TierTooLow => "tier_too_low".to_string(),
        Block::MissingInput(id) => format!("missing_input:{id}"),
        Block::OutputFull(id) => format!("output_full:{id}"),
        Block::SlotsBusy => "slots_busy".to_string(),
        Block::Switched => "switched_off".to_string(),
        Block::Unserved => "unserved".to_string(),
        Block::MissingFluid(id) => format!("missing_fluid:{id}"),
        Block::FluidFull(id) => format!("fluid_full:{id}"),
    }
}

pub(crate) fn format_wait(wait: Wait) -> Cow<'static, str> {
    match wait {
        Wait::None => Cow::Borrowed("none"),
        Wait::Status(s) => Cow::Owned(format!("status:{s:?}")),
        Wait::PortLimit => Cow::Borrowed("port_limit"),
        Wait::SourceShort => Cow::Borrowed("source_short"),
        Wait::Link(i) => Cow::Owned(format!("link:{i}")),
        Wait::NoPath => Cow::Borrowed("no_path"),
    }
}

pub(crate) fn format_furnace_block(block: FurnaceBlock) -> String {
    match block {
        FurnaceBlock::NoOrder => "no_order".to_string(),
        FurnaceBlock::MissingBricks => "missing_bricks".to_string(),
    }
}
