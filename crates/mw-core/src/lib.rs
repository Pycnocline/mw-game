//! 工业链条两端共用的数据类型。时间只有一条整数轴，单位是游戏毫秒。
//!
//! 职责：订单、配方时长、供电指令和状态快照的定义，通用本地化（[`i18n`]）与指令标准名（[`names`]）。
//! 不做：推进模拟（在 `mw-industry`）、读写文件、任何界面。
//! 依赖边界：只依赖标准库；默认不带语言资源，客户端用 `client-i18n` 特性打开。
#![forbid(unsafe_code)]
#![warn(missing_docs)]

pub mod i18n;
pub mod names;

/// 一条固定时长的产线配方：每道工序整批进出，件数一比一。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Recipe {
    /// 压制一批的时长，毫秒。
    pub press_batch_ms: u64,
    /// 一批从压制送到装配的时长，毫秒。
    pub transport_ms: u64,
    /// 装配一批的时长，毫秒。
    pub assembly_batch_ms: u64,
}

/// 一张订单。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Order {
    /// 订单总件数。
    pub units: u64,
    /// 每批最多几件。
    pub batch_units: u64,
}

/// 在指定时刻接通或切断压机供电的指令。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PowerCommand {
    /// 生效的游戏时间，毫秒。
    pub at_ms: u64,
    /// 指令序号；同一时刻的多条指令按它先后执行。
    pub seq: u64,
    /// 生效后压机是否通电。
    pub powered: bool,
}

/// 交付时间的估计，只按当下状态推算，不考虑已排队但还没生效的指令。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Delivery {
    /// 预计在这一游戏时刻全部交付，毫秒。
    At(u64),
    /// 压机断电，给不出时间。
    PressPowerOff,
}

/// 某一游戏时刻的产线状态。数量一律按件，在制的两项也是。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Snapshot {
    /// 快照对应的游戏时间，毫秒。
    pub at_ms: u64,
    /// 压机里正在加工的件数。
    pub pressing: u64,
    /// 当前这一批已经压了多久，毫秒。
    pub press_progress_ms: u64,
    /// 压机是否通电。
    pub press_powered: bool,
    /// 累计已经压完的件数。
    pub pressed: u64,
    /// 正在运往装配的件数。
    pub in_transit: u64,
    /// 已送到、等待装配的件数。
    pub waiting: u64,
    /// 装配中的件数。
    pub assembling: u64,
    /// 累计已交付的件数。
    pub delivered: u64,
    /// 全部交付的时间估计。
    pub delivery: Delivery,
}
