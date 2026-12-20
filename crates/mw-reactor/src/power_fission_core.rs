//! 裂变堆芯内容组：部件数值、慢化与散热片的分账，以及整块格子的稳态汇总。
//!
//! 热量单位为“热”，发电单位为“单位/秒”。格子的逐毫秒推进、降功率与停堆见
//! [`crate::fission::Core`]；本模块只给出内容登记的数值与可直接核对的纯函数。

use crate::fission::{rates, Layout, Mode};

/// 堆芯控制器登记 id。
pub const CONTROLLER_ID: &str = "base:fission_core_controller_t3";
/// 燃料棒登记 id。
pub const ROD_ID: &str = "base:fission_fuel_rod";
/// 慢化块登记 id。
pub const MODERATOR_ID: &str = "base:fission_moderator";
/// 散热片登记 id。
pub const SINK_ID: &str = "base:fission_heat_sink";
/// 堆壳登记 id。
pub const CASING_ID: &str = "base:fission_core_casing_t3";
/// 乏燃料棒登记 id；耗尽的燃料棒留在格子里，直到被取出。
pub const SPENT_ID: &str = "base:fission_rod_spent";

/// 格子边长（5 × 5）。
pub const GRID: usize = 5;
/// 发电口能级。
pub const PORT_LEVEL: u8 = 3;
/// 堆壳容量（热）。
pub const SHELL_CAPACITY_HEAT: u64 = 9_600;
/// 燃料棒基础发电（单位/秒）。
pub const ROD_BASE_POWER: u64 = 20;
/// 燃料棒基础发热（热/秒）。
pub const ROD_BASE_HEAT: u64 = 12;
/// 燃料棒满功率可运行的秒数。
pub const ROD_FULL_POWER_SECONDS: u64 = 7_200;
/// 每块相邻慢化块给燃料棒基础发电增加的百分比。
pub const MODERATOR_BONUS_PCT: u64 = 25;
/// 散热片每秒最多吸收的热量。
pub const SINK_ABSORB_PER_S: u64 = 10;

/// 一根不与其他燃料棒相邻、旁边有 `moderators` 块慢化块的燃料棒的发电（单位/秒）。
/// 相邻燃料棒之间的耦合由 [`summarize`] 经 [`crate::fission::rates`] 计入。
pub fn moderated_power(moderators: u64) -> u64 {
    ROD_BASE_POWER + ROD_BASE_POWER * MODERATOR_BONUS_PCT * moderators / 100
}

/// 一块散热片收到 `incoming` 热/秒时，返回（吸收量，溢出进堆壳的量）。
pub fn sink_split(incoming: u64) -> (u64, u64) {
    let absorbed = incoming.min(SINK_ABSORB_PER_S);
    (absorbed, incoming - absorbed)
}

/// 燃料棒满功率运行了 `full_power_seconds` 秒后是否已耗尽。
pub fn rod_is_spent(full_power_seconds: u64) -> bool {
    full_power_seconds >= ROD_FULL_POWER_SECONDS
}

/// 堆壳热量 `heat` 占容量的千分比，向下取整，上限 1,000。
pub fn shell_permille(heat: u64) -> u64 {
    (u128::from(heat) * 1_000 / u128::from(SHELL_CAPACITY_HEAT)).min(1_000) as u64
}

/// 满功率稳态汇总，每秒计。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Summary {
    /// 总发电（单位/秒）。
    pub power: u64,
    /// 净进入堆壳的热量（热/秒，向零取整）；负值表示散热片剩余吸热在给堆壳降温。
    pub shell_heat: i64,
    /// 在运行的燃料棒数。
    pub rods: u32,
    /// 散热片数。
    pub sinks: u32,
    /// 慢化块数。
    pub moderators: u32,
}

/// 按满功率汇总一块格子，所有燃料棒视为新装入。
pub fn summarize(layout: &Layout) -> Summary {
    let r = rates(layout, &layout.live_rods(), Mode::Full);
    let count = |kind| {
        layout
            .cells
            .iter()
            .flatten()
            .filter(|&&c| c == kind)
            .count() as u32
    };
    use crate::fission::Cell;
    Summary {
        power: r.power_x2 / 2,
        shell_heat: r.shell_heat_x24 / 24,
        rods: count(Cell::Rod),
        sinks: count(Cell::Sink),
        moderators: count(Cell::Moderator),
    }
}
