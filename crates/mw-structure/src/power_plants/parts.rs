//! 大型设备上单独放、单独拆、单独右键的部件：是哪几种、各用哪个方块、摆在蓝图的哪一格。
//!
//! 部件格是可空的口位：放部件方块、外壳或空着都成形，缺部件由接线模块停机并说明，拆掉一件不会丢掉
//! 整台设备里的东西。偏移相对控制器、朝北，和蓝图一样。

use super::plan::Plan;
use super::pool::CENTRE_Z;
use super::{BASIN_ID, BRICK_BOILER_ID, DRY_STORE_ID, GRAND_TURBINE_ID, POOL_ID};

/// 一种部件。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PlantPart {
    /// 整机汽轮机组的高压缸。
    TurbineHp,
    /// 整机汽轮机组的低压缸，共三个。
    TurbineLp,
    /// 整机汽轮机组的发电机。
    TurbineGenerator,
    /// 整机汽轮机组的励磁机。
    TurbineExciter,
    /// 池式大堆芯的控制棒驱动机构。
    RodDrive,
    /// 池式大堆芯的换料机构。
    Refueler,
    /// 乏燃料水池的冷却循环泵。
    BasinPump,
    /// 乏燃料水池的装卸机。
    BasinHoist,
    /// 干式贮存场的储运吊机。
    StoreCrane,
    /// 砖砌锅炉的火箱，共三个。
    BoilerFirebox,
    /// 砖砌锅炉的水箱，和火箱一样多。
    BoilerTank,
}

/// 全部部件，编号按此顺序，只能往后加。
pub const PLANT_PARTS: [PlantPart; 11] = [
    PlantPart::TurbineHp,
    PlantPart::TurbineLp,
    PlantPart::TurbineGenerator,
    PlantPart::TurbineExciter,
    PlantPart::RodDrive,
    PlantPart::Refueler,
    PlantPart::BasinPump,
    PlantPart::BasinHoist,
    PlantPart::StoreCrane,
    PlantPart::BoilerFirebox,
    PlantPart::BoilerTank,
];

impl PlantPart {
    /// 部件方块名。
    pub fn block(self) -> &'static str {
        match self {
            Self::TurbineHp => "base:turbine_hp_casing_t6",
            Self::TurbineLp => "base:turbine_lp_casing_t6",
            Self::TurbineGenerator => "base:turbine_generator_t6",
            Self::TurbineExciter => "base:turbine_exciter_t6",
            Self::RodDrive => "base:pool_rod_drive_t6",
            Self::Refueler => "base:pool_refueler_t6",
            Self::BasinPump => "base:basin_cooling_pump_t6",
            Self::BasinHoist => "base:basin_hoist_t6",
            Self::StoreCrane => "base:cask_crane_t6",
            Self::BoilerFirebox => "base:boiler_firebox_t2",
            Self::BoilerTank => "base:boiler_water_tank_t2",
        }
    }

    /// 属于哪张蓝图。
    pub fn blueprint(self) -> &'static str {
        match self {
            Self::TurbineHp | Self::TurbineLp | Self::TurbineGenerator | Self::TurbineExciter => {
                GRAND_TURBINE_ID
            }
            Self::RodDrive | Self::Refueler => POOL_ID,
            Self::BasinPump | Self::BasinHoist => BASIN_ID,
            Self::StoreCrane => DRY_STORE_ID,
            Self::BoilerFirebox | Self::BoilerTank => BRICK_BOILER_ID,
        }
    }

    /// 部件格相对控制器的偏移，有几格就要几件。
    pub fn slots(self) -> &'static [[i32; 3]] {
        const C: i32 = CENTRE_Z;
        match self {
            Self::TurbineHp => &[[0, 3, 50]],
            Self::TurbineLp => &[[0, 4, 20], [0, 4, 30], [0, 4, 40]],
            Self::TurbineGenerator => &[[0, 3, 9]],
            Self::TurbineExciter => &[[0, 1, 1]],
            // 池沿上换料桥扫不到的两个斜角。
            Self::RodDrive => &[[5, 0, C - 8]],
            Self::Refueler => &[[-5, 0, C + 8]],
            Self::BasinPump => &[[-6, 0, 8]],
            Self::BasinHoist => &[[6, 0, 8]],
            Self::StoreCrane => &[[0, 0, 8]],
            Self::BoilerFirebox => &[[-1, 0, 1], [0, 0, 1], [1, 0, 1]],
            Self::BoilerTank => &[[-1, 1, 1], [0, 1, 1], [1, 1, 1]],
        }
    }
}

/// 把这张蓝图的部件格记进去；放部件的格子不放部件时收 `shell`。要在铺外皮之前调用。
pub(super) fn place(plan: &mut Plan, blueprint: &str, shell: &[String]) {
    for part in PLANT_PARTS.iter().filter(|p| p.blueprint() == blueprint) {
        let block = [part.block().to_owned()];
        for &at in part.slots() {
            plan.port(at, &block, shell, "supply", true);
        }
    }
}

/// 这张蓝图用到的部件方块名。
pub(super) fn blocks_of(blueprint: &str) -> impl Iterator<Item = String> + '_ {
    let mine = PLANT_PARTS
        .iter()
        .filter(move |p| p.blueprint() == blueprint);
    mine.map(|p| p.block().to_owned())
}
