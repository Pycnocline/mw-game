//! 展示测试世界生成器：在超平坦预设上按已装配的玩法包分区搭建**正在运转**的内容。
//!
//! 模块边界：本包只通过 `mw-play` 的公开接口（`VoxelGame`、`Industry`、`PackConfig`）读写世界，
//! 不碰任何玩法包的内部实现。分区内容从游戏当前装配的配方表等数据**自动派生**，
//! 玩法包升级或新接入后无需改本包即可进入下一次生成；没有对应分区的新包会被
//! [`coverage`] 检查拦下，逼着补分区或写明暂缓原因。
//!
//! - [`ctx`]：游戏驱动（传送、等区块、推进游戏时间）。
//! - [`factory`]：工厂区，每种设备一个“发电机 - 线缆 - 设备”单元，灌料后验证真的在产出。
//! - [`garden`]：花园区，像玩家一样开垦、播种，作物随游戏时间成熟。
//! - [`mega`]：万台规模的运转工厂，配方派生的模块成片铺开，预热后补料，随存档保存。
//! - [`wells`]：流体田分区，水田上的抽水站持续出水。
//! - [`lines`]：物流分区，设备之间用物品管相连。
//! - [`routing`]：调度分区，仓库节点供货、请求节点按目标数补货。
//! - [`sorting`]：分拣分区，箱子经分拣口与岔口按名单、轮流分到不同的箱子。
//! - [`drawer_hub`]：联柜器与延伸件分区，管道把煤送进范围内已装煤的抽屉柜。
//! - [`drawers`]：抽屉柜分区，每格容量、加深件与一种物品只占一格。
//! - [`vacuum`]：吸物箱分区，地面石框标出六格吸取范围，名单只收煤。
//! - [`kiln`]：窑炉分区，多方块窑体加热出料。
//! - [`plants`]：大型发电设备分区，焚烧炉与汽轮机多方块向发电缓冲出电。
//! - [`reactors`]：反应堆分区，裂变、富集、等离子涡轮与聚变环。
//! - [`nuclear`]：核电站样板厂区，约十二万格，大小堆芯与汽轮机按蓝图摆在厂房里真的发电。
//! - [`endgame`]：终局分区，微粒收集器接五档电源，持续产出星际微粒。
//! - [`lab`]：基因实验室分区，终端的供电、营养液按钮与库存读数。
//! - [`magic`]：魔法分区，存储终端、注谐台、仪式祭台、熬釜、药草蒸馏器经站点宿主运转，另有一张谐质存储网络。
//! - [`resolver`]：解析炉分区，一份区域样本出一批三种产物，读档后余量续算。
//! - [`tower`]：分层储能塔分区，三层塔成形入网，存量读档后保留。
//! - [`vault`]：库网分区，盘架、线路、终端联网。
//! - [`campus`]：样板厂区，各自单独一个存档。
//! - [`coverage`]：玩法包与分区的对照检查。
//! - [`report`]：写出分区坐标说明。
#![warn(missing_docs)]
#![forbid(unsafe_code)]

pub mod apiary;
mod battery_hall;
pub mod campus;
mod chip_hall;
mod chip_shop;
mod chip_yard;
pub mod coverage;
pub mod ctx;
pub mod disposal;
pub mod drawer_hub;
pub mod drawers;
pub mod endgame;
pub mod factory;
pub mod farm;
pub mod fauna;
pub mod fluid_cells;
pub mod frequency;
pub mod garden;
#[cfg(test)]
mod hall_footprints;
pub mod kiln;
pub mod lab;
pub mod lines;
pub mod locks;
pub mod looks;
pub mod magic;
pub mod magic_net;
pub mod magic_team;
pub mod mega;
pub mod mega_grid;
pub mod nuclear;
mod nuclear_desk;
mod nuclear_fuel;
mod nuclear_grand;
pub mod nuclear_loop;
mod nuclear_store;
mod pack_hall;
mod pack_shop;
mod pack_yard;
pub mod plants;
mod port_tanks;
pub mod reactors;
mod refinery_hall;
pub mod report;
pub mod resolver;
pub mod routing;
pub mod running_hall;
pub mod sky_towers;
pub mod smelting;
pub mod sorting;
mod steel_hall;
pub mod tower;
pub mod vacuum;
pub mod vault;
pub mod vista;
pub mod wells;
mod works_hall;
mod works_yard;

/// 一个分区在世界里的位置与验证结果，供 [`report`] 汇总。
#[derive(Clone, Debug, Default)]
pub struct ZoneReport {
    /// 分区稳定标识，如 `factory`。
    pub id: String,
    /// 分区中心的方块坐标（x、y、z）。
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
