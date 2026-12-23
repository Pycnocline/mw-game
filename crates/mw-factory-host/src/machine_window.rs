//! 机器窗口的只读内容：状态、进度、能耗、输入输出槽，发电机另有出力与油箱。
//!
//! 单机界面与联机查询（`MWF1`）共用同一份数据：宿主只把它画出来。物品用稳定物品键而不是
//! 工厂内部编号，所以客户端的物品表与服务端不同也能显示。编码为规范小端，版本字节在前，
//! 解码拒绝截断与多余字节。

use crate::plant_reason::{missing_part, plant_reason};
use crate::{FactoryState, MeterReadout};
use mw_gridstore::power_monitoring_later::OutageReason;
use mw_machine::{Diagnosis, GeneratorView, MachineView, Resource, SourceStall};
use mw_mod_storage::PumpedReadout;
use mw_power::{LinkKind, TermStatus, Wait};
use mw_world::BlockPos;

/// 状态大类：运转、停摆（电网没给够）、闲置（没活干）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WindowState {
    /// 正在生产。
    Running,
    /// 有批次但电网没给够，原因见 [`MachineWindow::reason`]。
    Paused,
    /// 没有批次可做，原因见 [`MachineWindow::reason`]。
    Idle,
}

/// 机器窗口内容。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MachineWindow {
    /// 工厂域修订，窗口命令的 `expect_rev` 用它。
    pub rev: u64,
    /// 状态大类。
    pub state: WindowState,
    /// 原因编码：停摆时 1 过压、2 档位不符、3 无供电、4 电量不足、5 端口限流、6 线路过载、
    /// 7 远程链路满、8 母线端站满、9 无供电而且挨着没带动它的水轮或风机；
    /// 闲置时 1 没有配方、2 档位太低、3 缺料、4 输出满、5 输出罐满、6 开关件停机、7 反应堆没有厂房，
    /// 发电设备另有 8 头顶被挡、9 没有风或日光、10 旁边没有流水、11 没有燃料、12 没有机器用电；
    /// 13 输入罐里剩着别的流体；大型发电设备另有 14 没有水、15 没有蒸汽、16 没有叶轮、17 蒸汽送不出去
    /// 而停堆、18 冷凝水排不出去、19 出口满、20 被人关到零、21 没有冷却液、22 待机，缺燃料与没人用电
    /// 仍是 11、12；要挨着柜子的机器另有 23 缺控制柜、24 缺配电柜、25 缺上下料台、26 控制柜关着，27 发电设备缺部件，28 缺工序段；0 为无。
    pub reason: u8,
    /// 放不下的产物：物品键（输出满）或流体键（输出罐满），否则空。
    pub reason_item: String,
    /// 缺料时缺哪几种、差多少。
    pub missing: Vec<MissingRow>,
    /// 最靠前批次的进度与总时长（毫秒），没有批次为 `(0, 0)`。
    pub progress: (u64, u64),
    /// 已耗能量（毫单位）。
    pub energy: u64,
    /// 输入槽内容：物品键与件数。
    pub inputs: Vec<(String, u32)>,
    /// 输出槽内容：物品键与件数。
    pub outputs: Vec<(String, u32)>,
    /// 机器是发电机时的出力与油箱。
    pub generator: Option<GeneratorWindow>,
    /// 这台机器能做的全部配方，按配方表顺序；发电机为空。
    pub recipes: Vec<RecipeRow>,
    /// 玩家指定的配方编号，`None` 为按库存自动选。
    pub choice: Option<u32>,
    /// 汽轮机的进汽阀：有效值、叶轮默认值与上限（毫升/秒）；不是装着叶轮的汽轮机为 `None`。
    pub valve: Option<(u64, u64, u64)>,
    /// 电网计量表的通过功率与时段累计；不是计量表为 `None`。
    pub meter: Option<MeterReadout>,
    /// 断电记录仪最近的记录（最新在前，最多 8 条）；不是记录仪为 `None`。
    pub outages: Option<Vec<OutageRow>>,
    /// 抽水蓄能站的读数；不是蓄能站为 `None`。
    pub pumped: Option<PumpedReadout>,
    /// 六个面进出的打包值（见 `mw_machine::Machine::faces`）；不是机器或全通为 0。
    pub faces: u16,
    /// 机器自带的小储罐，输入在前。
    pub tanks: Vec<crate::SideTank>,
}

/// 窗口里列出的一条停摆记录。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OutageRow {
    /// 距现在的游戏毫秒。
    pub age_ms: u64,
    /// 停摆机器的位置。
    pub pos: [i32; 3],
    /// 是断电（无供电、无路径）；否则是其他原因的暂停。
    pub blackout: bool,
}

/// 缺的一种料。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MissingRow {
    /// 物品键或流体键。
    pub key: String,
    /// 是否为流体（量的单位是毫升）。
    pub fluid: bool,
    /// 现有量。
    pub have: u32,
    /// 做一批需要的量。
    pub need: u32,
}

/// 窗口里列出的一条配方：编号、需要的与产出的物品（稳定物品键与件数）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecipeRow {
    /// 配方编号，选配方命令用它。
    pub id: u32,
    /// 输入。
    pub inputs: Vec<(String, u32)>,
    /// 产出。
    pub outputs: Vec<(String, u32)>,
}

/// 发电机一侧的窗口内容。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GeneratorWindow {
    /// 当前出力与最大出力。
    pub output: (u64, u64),
    /// 免费电源（日光、风）没有油箱。
    pub free: bool,
    /// 油箱现量与容量（毫单位）。
    pub fuel: (u64, u64),
    /// 可接受的燃料：物品键与每件能量。
    pub fuel_items: Vec<(String, u64)>,
}

/// `link` 是被占满的那条链路的种类（若知道）：7 为远程链路，8 为母线端站。
fn wait_code(w: Wait, link: impl Fn(usize) -> Option<LinkKind>) -> u8 {
    match w {
        Wait::None => 0,
        Wait::Status(TermStatus::Overvoltage) => 1,
        Wait::Status(TermStatus::TierTooLow | TermStatus::TierConflict) => 2,
        Wait::Status(TermStatus::NoSupply) | Wait::NoPath => 3,
        Wait::Status(TermStatus::Ok) | Wait::SourceShort => 4,
        Wait::PortLimit => 5,
        Wait::Link(i) => match link(i) {
            Some(LinkKind::Remote) => 7,
            Some(LinkKind::Terminal { .. }) => 8,
            _ => 6,
        },
    }
}

/// 只发电、不加工的设备：在出力就算运行，否则说明为什么。
fn source_state(g: &GeneratorView) -> (WindowState, u8) {
    let reason = match g.stall {
        _ if g.output > 0 => return (WindowState::Running, 0),
        Some(SourceStall::Covered) => 8,
        Some(SourceStall::Lull) => 9,
        Some(SourceStall::NoFlow) => 10,
        Some(SourceStall::NoFuel) => 11,
        None => 12,
    };
    (WindowState::Idle, reason)
}

impl FactoryState {
    /// 某位置机器（或发电机）的窗口内容；那里什么都没有为 `None`。`rev` 由宿主传入。
    pub fn machine_window(&self, pos: BlockPos, rev: u64) -> Option<MachineWindow> {
        // 调度台和配套组件有自己的页面，不当普通机器开窗。
        if self.dock_view(pos).is_some() || self.is_rig_module(pos) {
            return None;
        }
        let ind = &self.industry;
        let name = |id: u32| {
            let items = ind.items();
            ((id as usize) < items.len()).then(|| items.get(mw_items::ItemId(id)).key.clone())
        };
        let stacks = |v: Vec<(u32, u32)>| -> Vec<(String, u32)> {
            v.into_iter()
                .filter_map(|(id, n)| Some((name(id)?, n)))
                .collect()
        };
        let generator = ind.generator_status(pos).map(|g| GeneratorWindow {
            output: (g.output, g.max_output),
            free: g.free,
            fuel: (g.fuel, g.fuel_cap),
            fuel_items: g
                .fuel_items
                .iter()
                .filter_map(|(id, e)| Some((name(*id)?, *e)))
                .collect(),
        });
        let diagnosis = ind.shop.diagnose(pos);
        let fluid = |id: u32| ind.fluid_key(id).unwrap_or_default().to_owned();
        let (state, reason, reason_item, missing) = match diagnosis {
            None | Some(Diagnosis::NoRecipe) => (WindowState::Idle, 1, None, vec![]),
            Some(Diagnosis::Running) => (WindowState::Running, 0, None, vec![]),
            Some(Diagnosis::NoPower(w)) => {
                let mut code = wait_code(w, |i| ind.link_kind(i));
                // 挨着水轮或风机还没电：那架没在转，或者正带着别的机器。
                if code == 3 && ind.shop.factory.cables.touches_source(pos) {
                    code = 9;
                }
                (WindowState::Paused, code, None, vec![])
            }
            Some(Diagnosis::TierTooLow) => (WindowState::Idle, 2, None, vec![]),
            Some(Diagnosis::Missing(list)) => {
                let rows = list
                    .into_iter()
                    .filter_map(|s| {
                        let (key, is_fluid) = match s.what {
                            Resource::Item(i) => (name(i)?, false),
                            Resource::Fluid(f) => (fluid(f), true),
                        };
                        Some(MissingRow {
                            key,
                            fluid: is_fluid,
                            have: s.have,
                            need: s.need,
                        })
                    })
                    .collect();
                (WindowState::Idle, 3, None, rows)
            }
            Some(Diagnosis::OutputBlocked(i)) => (WindowState::Idle, 4, name(i), vec![]),
            Some(Diagnosis::FluidBlocked(f)) => (WindowState::Idle, 5, Some(fluid(f)), vec![]),
            Some(Diagnosis::TankOccupied(f)) => (WindowState::Idle, 13, Some(fluid(f)), vec![]),
            Some(Diagnosis::Switched) => (WindowState::Idle, 6, None, vec![]),
            Some(Diagnosis::Unserved) => {
                let (code, part) = self.unserved_reason(pos);
                (WindowState::Idle, code, part, vec![])
            }
        };
        let machine = ind.read_machine(pos, |m| {
            let progress = m
                .batches()
                .first()
                .map_or((0, 0), |b| (b.progress_ms, b.duration_ms));
            (
                progress,
                m.energy_used(),
                stacks(m.input.items()),
                stacks(m.output.items()),
            )
        });
        let meter = ind.shop.factory.meter_power(pos).map(|power| MeterReadout {
            power,
            totals: self.meter_log.totals(pos),
            health: self.meter_log.health(&ind.shop.factory, ind.now_ms(), pos),
        });
        let now = ind.now_ms();
        let outages = self.outage.recent(pos, now).map(|list| {
            list.into_iter()
                .map(|e| OutageRow {
                    age_ms: now.saturating_sub(e.at_ms),
                    pos: e.pos,
                    blackout: e.reason == OutageReason::Blackout,
                })
                .collect()
        });
        let pumped = self.pumped_at(pos);
        let bare = machine.is_none() && generator.is_none() && meter.is_none();
        if bare && outages.is_none() && pumped.is_none() {
            return None;
        }
        let recipes = ind
            .shop
            .recipes_at(pos)
            .iter()
            .map(|r| RecipeRow {
                id: r.id,
                inputs: stacks(r.inputs.iter().map(|&(i, n)| (i, n)).collect()),
                outputs: stacks(r.outputs.iter().map(|&(i, n)| (i, n)).collect()),
            })
            .collect();
        let choice = ind.read_machine(pos, |m| m.recipe_choice()).flatten();
        let faces = ind.read_machine(pos, |m| m.faces()).unwrap_or(0);
        // 发电设备没有机器诊断，按出力和停转原因给状态；其余读数件闲置且不给原因。
        let (state, reason) = match (&machine, ind.generator_status(pos)) {
            (Some(_), _) => (state, reason),
            (None, Some(g)) => source_state(&g),
            (None, None) => (state, 0),
        };
        // 大堆芯不在合格的反应堆厂房里时限了功率，让玩家知道为什么。
        let (state, reason) = plant_reason(&self.powerplants, pos).unwrap_or((state, reason));
        let reason_item = missing_part(&self.powerplants, pos).or(reason_item);
        let (progress, energy, inputs, outputs) = machine.unwrap_or_default();
        Some(MachineWindow {
            rev,
            state,
            reason,
            reason_item: reason_item.unwrap_or_default(),
            missing,
            progress,
            energy,
            inputs,
            outputs,
            generator,
            recipes,
            choice,
            valve: self.powerplants.valve_range(pos),
            meter,
            outages,
            pumped,
            faces,
            tanks: ind.side_tanks(pos),
        })
    }
}

#[cfg(test)]
mod wait_tests;
