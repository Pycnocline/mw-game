//! 电网储能系统的只读视图、事件与内部设备状态。

use mw_gridstore::{Cabinet, HeadPolicy, Station};

/// 单刻储能柜或抽水蓄能发生实际充放电后向同刻后续阶段发出的事件。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GridStoreDispatched {
    /// 事件触发时的游戏毫秒。
    pub now_ms: u64,
    /// 本刻合计充入（或抽水消耗）的能量，单位微单位。
    pub charged_mu: u64,
    /// 本刻合计放出的能量，单位微单位。
    pub discharged_mu: u64,
}

/// 单个储能柜的只读视图。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CabinetView {
    /// 储能柜编号。
    pub id: u32,
    /// 储能柜等级（`1..=3`）。
    pub tier: u8,
    /// 单端口最大传输功率，单位每毫秒微单位（等价于每单位秒）。
    pub port_cap: u64,
    /// 当前储存能量，单位微单位。
    pub stored_mu: u64,
}

/// 单座抽水蓄能电站的只读视图。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StationView {
    /// 电站编号。
    pub id: u32,
    /// 当前水头高度。
    pub head: u32,
    /// 当前是否处于故障停机状态。
    pub broken: bool,
    /// 当前等价储存能量，单位微单位。
    pub stored_mu: u64,
    /// 当前水头下最大可储能量上限，单位整数单位。
    pub max_units: u64,
    /// 当前安装水泵/水轮机组合的往返效率千分比。
    pub round_trip_permille: u64,
}

/// 储能、抽水蓄能与输电系统可跨线程读取的只读快照。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GridStoreSnapshot {
    /// 当前推进到的游戏毫秒。
    pub now_ms: u64,
    /// 已登记储能柜数量。
    pub cabinet_count: usize,
    /// 已登记抽水蓄能电站数量。
    pub pumped_count: usize,
    /// 已登记输电线路数量。
    pub line_count: usize,
    /// 当前全系统总储能（储能柜 + 抽水蓄能），单位微单位。
    pub total_stored_mu: u64,
    /// 自开局或读档以来累计充入能量，单位微单位。
    pub total_charged_mu: u64,
    /// 自开局或读档以来累计放出能量，单位微单位。
    pub total_discharged_mu: u64,
    /// 已登记输电线路的可用容量总和，单位功率。
    pub line_capacity_sum: u64,
    /// 电力仪表最近一次有效记录到的吞吐功率。
    pub meter_last_power: u64,
    /// 全部储能柜视图，按编号升序。
    pub cabinets: Vec<CabinetView>,
    /// 全部抽水蓄能电站视图，按编号升序。
    pub stations: Vec<StationView>,
}

pub(crate) struct CabinetEntry {
    pub tier: u8,
    pub cabinet: Cabinet,
    pub charge_units: u64,
    pub discharge_units: u64,
}

pub(crate) struct StationEntry {
    pub head: u32,
    pub broken: bool,
    pub policy: HeadPolicy,
    pub station: Station,
    pub pump_supply: u64,
    pub turbine_demand: u64,
}

#[derive(Clone, Copy)]
pub(crate) struct LineSpec {
    pub tier: u8,
    pub count: u8,
    pub segment_tier: u8,
    pub capacity: u64,
}
