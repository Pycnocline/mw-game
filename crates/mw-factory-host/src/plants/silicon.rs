//! 半导体厂：沙拉成硅晶锭，切片、清洗、掺杂、镀膜，再光刻、刻蚀成裸片。数值都是暂定。
//!
//! 光刻从信息时代（5 档）起。镀膜以前的几道不分代，光刻机和刻蚀机的档位决定做第几代裸片。
//! 切割机升档换更细的锯线，同一根晶锭多出一两片。
//! 每行是一个工位的数，都要挨着控制柜和配电柜。清洗、注入、镀膜、刻蚀的工位小，两个才顶得上一台光刻机的节拍。

use mw_mod_plant::Module;
use mw_plant_hall::{Capability, Need, Per};

use super::{Goods, Plant, Step};

/// 光刻要求的最低洁净度。
const CLEAN: u8 = 90;
/// 每台排风扇管这么多格内部空间：刻蚀和清洗的废气要排走。
const CELLS_PER_FAN: u64 = 2000;
/// 每档设备每秒用电，乘以档位。
const POWER_PER_TIER: u64 = 20;

/// 每个工位都要的配套。
const WIRED: &[Module] = &[Module::Control, Module::Power];

const STEP: Step = Step {
    recipe: 1,
    tier: 5,
    power: POWER_PER_TIER * 5,
    modules: WIRED,
    ..Step::EMPTY
};

pub(super) const PLANT: Plant = Plant {
    name: "wafer",
    terminal: "plant_terminal_wafer",
    clean: CLEAN,
    needs: &[Need {
        capability: Capability::Exhaust,
        amount: 1,
        per: Per::Cells(CELLS_PER_FAN),
    }],
    steps: &[
        Step {
            block: "crystal_puller_t5",
            inputs: &[("sand", 3)],
            fluids_in: &[("hydrogen", 100)],
            outputs: &[("boule_silicon", 1)],
            ms: 12_000,
            ..STEP
        },
        saw("wafer_saw_t5", 5, &[("wafer_blank", 4)]),
        saw("wafer_saw_t6", 6, &[("wafer_blank", 5)]),
        saw("wafer_saw_t7", 7, &[("wafer_blank", 6)]),
        Step {
            block: "wafer_cleaner_t5",
            inputs: &[("wafer_blank", 4)],
            fluids_in: &[("distilled_water", 200)],
            // 没装出液口就直接排掉；接到净水厂能收回四分之三。
            fluids_out: &[("waste_water", 200)],
            outputs: &[("wafer_clean", 4)],
            ms: 8_000,
            power: 50,
            ..STEP
        },
        Step {
            block: "wafer_implanter_t5",
            inputs: &[("wafer_clean", 2)],
            outputs: &[("wafer_doped", 2)],
            ms: 8_000,
            power: 100,
            ..STEP
        },
        Step {
            block: "film_coater_t5",
            inputs: &[("wafer_doped", 4)],
            fluids_in: &[("oxygen", 100)],
            outputs: &[("wafer_filmed", 4)],
            ms: 16_000,
            power: 50,
            ..STEP
        },
        stepper("wafer_stepper_t5", 5, &[("wafer_g2", 1)]),
        stepper("wafer_stepper_t6", 6, &[("wafer_g3", 1)]),
        stepper("wafer_stepper_t7", 7, &[("wafer_g4", 1)]),
        etcher("wafer_etcher_t5", 5, &[("wafer_g2", 1)], &[("chip_g2", 8)]),
        etcher("wafer_etcher_t6", 6, &[("wafer_g3", 1)], &[("chip_g3", 8)]),
        etcher("wafer_etcher_t7", 7, &[("wafer_g4", 1)], &[("chip_g4", 8)]),
    ],
};

/// 第 `tier` 档设备的共有部分。
const fn at(block: &'static str, tier: u8) -> Step {
    Step {
        block,
        recipe: tier as u32 - 3,
        tier,
        power: POWER_PER_TIER * tier as u64,
        modules: WIRED,
        ..Step::EMPTY
    }
}

/// 切片：一根晶锭出几片原片。
const fn saw(block: &'static str, tier: u8, outputs: Goods) -> Step {
    Step {
        inputs: &[("boule_silicon", 1)],
        outputs,
        ms: 6_000,
        ..at(block, tier)
    }
}

/// 光刻：给镀膜片曝光。
const fn stepper(block: &'static str, tier: u8, outputs: Goods) -> Step {
    Step {
        inputs: &[("wafer_filmed", 1)],
        fluids_in: &[("distilled_water", 100)],
        outputs,
        ms: 8_000,
        ..at(block, tier)
    }
}

/// 刻蚀：一片曝光片出至多八枚裸片，洁净度越高废片越少。
const fn etcher(block: &'static str, tier: u8, inputs: Goods, outputs: Goods) -> Step {
    Step {
        inputs,
        fluids_in: &[("hydrogen", 50)],
        outputs,
        ms: 12_000,
        power: POWER_PER_TIER * tier as u64 / 2,
        graded: true,
        ..at(block, tier)
    }
}
