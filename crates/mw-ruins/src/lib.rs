//! 遗迹与浮礁。布局、坐标求值和战利品只依赖输入，不读取邻块或共享随机流。
//! 地面世界将 RuinStage 插在 trees 之后，浮礁世界用 island_worldgen 单独生成。
#![forbid(unsafe_code)]
#![allow(missing_docs)] // 待补文档，补完改为 warn，见 Issue 556

mod blocks;
mod home;
mod home_query;
mod island;
mod loot;
mod plan;
mod plot_dim;
mod plot_layout;
mod query;
mod stage;
pub mod world_deep_ruins;
pub mod world_deep_ruins_later;
pub mod world_frontier_islands;
pub mod world_pocket_plots;
pub mod world_pocket_plots_later;

pub use blocks::*;
pub use home::*;
pub use home_query::*;
pub use island::*;
pub use loot::*;
pub use plan::*;
pub use plot_dim::*;
pub use plot_layout::*;
pub use query::*;
pub use stage::*;

use mw_worldgen::hash::{below, hash3};

/// 对同一组键始终返回同一个 0..=9999 的判定值。
pub trait Rolls {
    fn roll(&self, salt: u32, a: i64, b: i64, c: i64) -> u16;
}

#[derive(Debug, Copy, Clone)]
pub struct SeededRolls {
    pub seed: i64,
}

impl Rolls for SeededRolls {
    fn roll(&self, salt: u32, a: i64, b: i64, c: i64) -> u16 {
        below(hash3(self.seed, salt, a, b, c), 10000) as u16
    }
}

// 保证整个足迹在本单元内，区块阶段不必扫描邻单元。
fn scatter(
    cell: i64,
    margin: i64,
    reach: i64,
    cx: i64,
    cz: i64,
    x: u16,
    z: u16,
) -> Option<(i64, i64)> {
    if margin < reach {
        return None;
    }
    let width = cell.checked_sub(margin.checked_mul(2)?)?;
    if width <= 0 {
        return None;
    }
    let at = |c: i64, value: u16| {
        let pos = c
            .checked_mul(cell)?
            .checked_add(margin + i64::from(value) % width)?;
        pos.checked_add(reach)?;
        pos.checked_sub(reach)?;
        Some(pos)
    };
    Some((at(cx, x)?, at(cz, z)?))
}
