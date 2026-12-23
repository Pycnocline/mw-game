//! 厂房对外的类型：出入口、宿主接口与只读状态。

use mw_plant_hall::Missing;
use mw_plant_line::Res;
use mw_world::BlockPos;
use std::collections::BTreeSet;

use mw_plant_parts::Module;

/// 出入口种类。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum PortKind {
    /// 进料。
    In,
    /// 出料。
    Out,
    /// 能量。
    Power,
}

/// 宿主对出入口实物的访问。
pub trait HallIo {
    /// 取走进料口里至多 `max` 件（流体按 [`Res::per_piece`] 折算），返回取到的物料；每种物料还不超过 `room` 给出的数。
    fn pull(&mut self, port: BlockPos, max: u64, room: &dyn Fn(Res) -> u64) -> Vec<(Res, u64)>;
    /// 这个出料口收不收这种固体货；此刻满着也算收。
    fn takes(&mut self, port: BlockPos, res: Res) -> bool;
    /// 向出料口放货，返回实际放下的数量。
    fn push(&mut self, port: BlockPos, res: Res, n: u64) -> u64;
}

/// 厂房没在满负荷生产的原因，只报最先要解决的一条。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stall {
    /// 外壳有缺口，或围不成一间。
    Open,
    /// 正在检测成形。
    Checking,
    /// 同一间里已经有一个同种终端在管，这一个闲着。
    Shared(BlockPos),
    /// 条件不足，见 [`HallView::missing`]。
    Conditions,
    /// 门开着，洁净度掉到开工线以下。
    DoorOpen,
    /// 供电不够满载用电。
    Power,
    /// 还没净化到开工线。
    Dirty,
    /// 厂内没有设备。
    NoDevices,
    /// 设备都停着，旁边缺这种配套组件。
    Module(Module),
    /// 设备都停着，旁边的控制柜关着。
    SwitchedOff,
    /// 缺这种料。
    Input(Res),
    /// 这种产物没处放：出口堵住，或厂里后道用不完。
    Output(Res),
}

/// 只读查询结果。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HallView {
    /// 终端位置。
    pub terminal: BlockPos,
    /// 是否正在重检（在制批次继续，不开新批）。
    pub checking: bool,
    /// 当前是否成形。
    pub formed: bool,
    /// 缺口坐标。
    pub gaps: Vec<BlockPos>,
    /// 现在卡在哪；正常生产为 `None`。
    pub stall: Option<Stall>,
    /// 开着的门数。
    pub open_doors: usize,
    /// 缺项。
    pub missing: Vec<Missing>,
    /// 洁净度百分比。
    pub cleanliness: u8,
    /// 开工要求的洁净度。
    pub required: u8,
    /// 嵌套层数。
    pub depth: usize,
    /// 台数。
    pub devices: u64,
    /// 在制批数。
    pub busy: u64,
    /// 满载用电。
    pub demand: u64,
}

/// 厂内一个组件的只读状态，连同它所在的那一组。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PieceView {
    /// 所在厂房的终端。
    pub terminal: BlockPos,
    /// 哪种配套；是工位时为 `None`。
    pub module: Option<Module>,
    /// 这个工位在不在干活；是配套时，组里有工位在干活就算。
    pub running: bool,
    /// 组里有几个工位。
    pub stations: usize,
    /// 组里几个工位在干活。
    pub busy: usize,
    /// 组里每种配套各几台。
    pub modules: Vec<(Module, usize)>,
    /// 是控制柜时，开着没有。
    pub on: Option<bool>,
    /// 组里有几台控制柜关着。
    pub off: usize,
    /// 还缺哪些配套；是工位时只说它自己缺的。
    pub lacking: BTreeSet<Module>,
    /// 组里配套齐全的工位满载用电。
    pub demand: u64,
    /// 要用的料与厂里现存多少；是工位时只列它自己的。
    pub inputs: Vec<(Res, u64)>,
    /// 做出的东西与厂里现存多少；范围同上。
    pub outputs: Vec<(Res, u64)>,
}
