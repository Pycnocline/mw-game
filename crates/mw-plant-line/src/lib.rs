//! 整厂聚合运算：同一厂房里同型号同配方的设备合成工位组整体推进。
//!
//! 设备是工位而不是独立状态机：在制批次按「开工时刻与进度相同」合批记数，
//! 推进开销随合批数增长，不随台数增长。不读世界，也不认识厂房条件；
//! 能否开工、实际产出和可用电力由调用方按 [`Conditions`] 给出。
//!
//! - 按固定 50 毫秒游戏刻推进，任意分步结果一致。
//! - 每件货只在一处：入口在途、库存、在制批次、待发、已交付。
//! - 厂内别的工位组要用的产物直接进库存接着加工，其余才从出料口送走。
//! - 缺料时各组轮流开一批（组按最小设备坐标排序）。
//! - 在制批次超过台数时撤销进度最少的批次并退料。
#![warn(missing_docs)]

mod group;
mod ledger;
mod line;
mod progress;
mod save;
mod start;

pub use group::{Cohort, DeviceKey, Group, GroupId};
pub use ledger::{Ledger, Port, Res, Stock};
pub use line::{Conditions, Line, TICK_MS};
