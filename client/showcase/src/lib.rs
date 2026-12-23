//! 样板场景搭建器：在超平坦预设上搭**正在运转**的样板厂房、核电站厂区和大型造型，
//! 以及光影验收景观。功能试玩（`mw-trials`）和出图用它现搭存档。
//!
//! 模块边界：本包只通过 `mw-play` 的公开接口读写世界，不碰任何玩法包的内部实现。
//!
//! - [`ctx`]：游戏驱动（传送、等区块、推进游戏时间）。
//! - [`campus`]：样板厂区与样板厂房，各自单独一个存档。
//! - [`running_hall`]：会运转的样板厂房。
//! - [`nuclear`]：核电站样板厂区，约十二万格，大小堆芯与汽轮机按蓝图摆在厂房里真的发电。
//! - [`sky_towers`]：双塔天桥。
//! - [`vista`]：光影验收景观。
#![warn(missing_docs)]
#![forbid(unsafe_code)]

mod alum_hall;
mod battery_hall;
pub mod campus;
mod campus_run;
mod car_hall;
mod car_shop;
mod car_yard;
mod chip_hall;
mod chip_shop;
mod chip_yard;
mod copper_hall;
pub mod ctx;
mod glass_hall;
mod glass_shop;
mod looks;
pub mod nuclear;
mod nuclear_desk;
mod nuclear_fuel;
mod nuclear_grand;
pub mod nuclear_loop;
mod nuclear_store;
#[cfg(test)]
mod nuclear_tests;
mod nuclear_warm;
mod pack_hall;
mod pack_shop;
mod pack_yard;
mod pcb_hall;
mod plants;
mod port_tanks;
mod refinery_hall;
pub mod running_hall;
pub mod sky_towers;
mod steel_hall;
pub mod vista;
mod works_hall;
mod works_yard;

/// 一处样板场景在世界里的位置与验证结果。
#[derive(Clone, Debug, Default)]
pub struct ZoneReport {
    /// 场景稳定标识，如 `nuclear`。
    pub id: String,
    /// 场景中心的方块坐标（x、y、z）。
    pub center: [i32; 3],
    /// 一行说明。
    pub title: String,
    /// 每个单元的结果行，前缀 `ok` 或 `FAIL`。
    pub lines: Vec<String>,
}

impl ZoneReport {
    /// 是否存在失败的单元。
    pub fn failed(&self) -> bool {
        self.lines.iter().any(|l| l.starts_with("FAIL"))
    }
}
