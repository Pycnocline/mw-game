//! 半导体厂：硅棒切成晶圆，晶圆光刻成芯片。数值都是暂定。
//!
//! 光刻从信息时代（5 档）起，三档设备依次做二、三、四代芯片。

use super::{Plant, Step};

/// 光刻要求的最低洁净度。
const CLEAN: u8 = 90;
/// 切片工时，毫秒。
const SAW_MS: u64 = 6000;
/// 光刻工时，毫秒。
const CHIP_MS: u64 = 8000;
/// 每档设备每秒用电，乘以档位。
const POWER_PER_TIER: u64 = 20;

pub(super) const PLANT: Plant = Plant {
    name: "wafer",
    terminal: "plant_terminal_wafer",
    clean: CLEAN,
    needs: &[],
    steps: &[
        saw("wafer_saw_t5", 5, &[("wafer_g2", 1)]),
        saw("wafer_saw_t6", 6, &[("wafer_g3", 1)]),
        saw("wafer_saw_t7", 7, &[("wafer_g4", 1)]),
        stepper("wafer_stepper_t5", 5, &[("wafer_g2", 1)], &[("chip_g2", 8)]),
        stepper("wafer_stepper_t6", 6, &[("wafer_g3", 1)], &[("chip_g3", 8)]),
        stepper("wafer_stepper_t7", 7, &[("wafer_g4", 1)], &[("chip_g4", 8)]),
    ],
};

type Goods = &'static [(&'static str, u32)];

/// 切片：一根硅棒出一片晶圆。
const fn saw(block: &'static str, tier: u8, outputs: Goods) -> Step {
    Step {
        block,
        recipe: tier as u32 - 3,
        tier,
        inputs: &[("rod_silicon", 1)],
        fluids_in: &[],
        outputs,
        fluids_out: &[],
        ms: SAW_MS,
        power: POWER_PER_TIER * tier as u64,
        graded: false,
    }
}

/// 光刻：一片晶圆出至多八枚芯片，洁净度越高废片越少。
const fn stepper(block: &'static str, tier: u8, inputs: Goods, outputs: Goods) -> Step {
    Step {
        block,
        recipe: tier as u32 - 3,
        tier,
        inputs,
        fluids_in: &[("distilled_water", 100)],
        outputs,
        fluids_out: &[],
        ms: CHIP_MS,
        power: POWER_PER_TIER * tier as u64,
        graded: true,
    }
}
