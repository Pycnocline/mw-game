//! 厂房条件与洁净度模型，见 `docs/design/industry-core/circuits.md` 第 2 节。
//!
//! 空间是否围合由 `mw-enclosure` 判断；本库在成形的内部上回答：能力点够不够、
//! 缺哪几项、洁净度随游戏时间怎么变、嵌套在第几层。不认识设备与配方。
//!
//! - 厂房类型 [`HallType`] 只是一张条件表，具体数值由内容层声明。
//! - [`census`] 汇总外壳与内部方块提供的能力点 [`Points`]。
//! - [`Air`] 按整数推进洁净度，分步与一次推进结果相同。
//! - [`depths`] 给出嵌套层数，[`evaluate`] 给出定级与缺项。
#![warn(missing_docs)]

mod air;
mod assess;
mod census;
mod nest;

pub use air::{chips_per_batch, Air, Supply, DOOR_DROP_TO, FALL_PER_SECOND, MAX_RISE_MILLI};
pub use assess::{evaluate, Assessment, HallType, Missing, Need, Per, Size};
pub use census::{census, Capability, Census, Points, FILTER_GRADES};
pub use nest::{depths, inner_minimum, MAX_DEPTH};
