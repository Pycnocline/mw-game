//! 热能与可再生发电系统的只读视图、事件与内部单元状态。

use mw_thermal::{Boiler, Turbine, TurbineLimit};

/// 发电来源分类：汽轮机 `0`、光伏 `1`、风电 `2`、水轮 `3`、燃料机组 `4`。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ThermalGenerated {
    /// 来源分类码（`0` 汽轮机，`1` 光伏，`2` 风电）。
    pub kind: u8,
    /// 发电机组编号。
    pub id: u32,
    /// 本刻实际产出电能，单位微单位（milliunits）。
    pub energy_mu: u64,
}

/// 单台锅炉的只读视图。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BoilerView {
    /// 锅炉编号。
    pub id: u32,
    /// 锅炉体格数（`1` 为小型锅炉，`2..=9` 为砖砌锅炉）。
    pub boxes: u32,
    /// 当前炉膛温度千分比（`0..=1000`）。
    pub heat_permille: u32,
    /// 当前炉内尚未送出的蒸汽存量，单位毫升。
    pub steam_ml: u64,
    /// 当前炉内剩余可用燃料热值，单位毫热。
    pub fuel_mheat: u64,
}

/// 单台汽轮机的只读视图。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TurbineView {
    /// 汽轮机编号。
    pub id: u32,
    /// 绑定的锅炉编号。
    pub boiler_id: Option<u32>,
    /// 汽轮机前端缓冲罐内的蒸汽存量，单位毫升。
    pub steam_tank_ml: u64,
    /// 当前转子已累计运行时间，单位毫秒。
    pub run_ms: u64,
    /// 当前转子是否已磨损到期。
    pub worn: bool,
    /// 最近一次推进时的受限原因。
    pub last_limit: TurbineLimit,
}

/// 热能与可再生发电系统可跨线程读取的只读快照。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ThermalSnapshot {
    /// 当前推进到的游戏毫秒。
    pub now_ms: u64,
    /// 已登记锅炉数。
    pub boiler_count: usize,
    /// 已登记汽轮机数。
    pub turbine_count: usize,
    /// 已登记风光和水轮机组数。
    pub renewable_count: usize,
    /// 自开局或读档以来锅炉累计产出的蒸汽总量，单位毫升。
    pub total_steam_ml: u64,
    /// 当前全部锅炉与燃料机组内剩余燃料热值合计，单位毫热。
    pub total_fuel_mheat: u64,
    /// 自开局或读档以来全部机组累计发电量，单位微单位。
    pub total_energy_mu: u64,
    /// 全部锅炉只读视图，按编号升序。
    pub boilers: Vec<BoilerView>,
    /// 全部汽轮机只读视图，按编号升序。
    pub turbines: Vec<TurbineView>,
}

pub(crate) struct BoilerUnit {
    pub boxes: u32,
    pub boiler: Boiler,
    pub steam_cap_ml: u64,
    pub steam_ml: u64,
    pub water_ml_s: u64,
    pub steam_wanted_ml_s: u64,
    pub fuel_mheat: u64,
}

pub(crate) struct TurbineUnit {
    pub turbine: Turbine,
    pub boiler_id: Option<u32>,
    pub steam_tank_ml: u64,
    pub valve_ml_s: u64,
    pub load_units_s: u64,
    pub port_cap: u64,
    pub last_limit: TurbineLimit,
}

pub(crate) enum RenewableUnit {
    River {
        per_cell: u64,
        flow: u32,
        carry: u64,
    },
    Fuel {
        machine: mw_thermal::Generator,
        load: u64,
    },
    Solar {
        peak_units: u64,
    },
    Wind {
        rated_units: u64,
        height: i32,
        solid_in_sphere: u32,
        wind_rem: u64,
    },
}
