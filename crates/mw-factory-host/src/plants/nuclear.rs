//! 反应堆厂房：没有自己的工序，只给里面的池式大堆芯提供封闭和排风条件。

use mw_plant_hall::{Capability, Need, Per};

use super::Plant;

/// 厂房类型名，发电设备按它找厂房。
pub(crate) const REACTOR_HALL: &str = "reactor";
/// 每台排风扇管这么多格内部空间（暂定）。
const CELLS_PER_FAN: u64 = 5000;

pub(super) const PLANT: Plant = Plant {
    name: REACTOR_HALL,
    terminal: "plant_terminal_reactor",
    clean: 0,
    needs: &[Need {
        capability: Capability::Exhaust,
        amount: 1,
        per: Per::Cells(CELLS_PER_FAN),
    }],
    steps: &[],
};
