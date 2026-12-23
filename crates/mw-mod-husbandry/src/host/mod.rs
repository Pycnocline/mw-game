//! 畜牧玩法包的宿主无关部分：常量与声明、存档编码和交互规则。
//! 单机（`mw-play`）与实时服务端（`mw-network`）都经此驱动牧场，
//! 两边只负责把结果写回各自的世界：生物、掉落与背包。

mod data;
mod iface;
mod rules;
#[cfg(test)]
mod sim_tests;
#[cfg(test)]
mod tests;

pub use crate::{AnimalStatus, AnimalUse};
pub use data::*;
pub use iface::{Cell, PastureHost, PenPos, Stray};
pub use rules::{HusbandryHost, TroughUse};
