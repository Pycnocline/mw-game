//! 净水厂：废水先沉淀出上清水，曝气养菌吃掉脏东西，再过滤回纯水；沉下来的污泥压成泥饼送去焚烧。
//! 堆芯排出的惰性废液走另一座蒸发塔。数值都是暂定。
//!
//! 收回来的纯水正好供晶圆清洗，所以芯片厂和净水厂能接成一圈，每圈少掉四分之一，由新水补上。
//! 一座沉淀池配两座曝气池和一组过滤罐。池子有味道，厂房要排风。

use mw_mod_plant::Module;
use mw_plant_hall::{Capability, Need, Per};

use super::{Plant, Step};

/// 每台排风扇管这么多格内部空间。
const CELLS_PER_FAN: u64 = 4000;

/// 各行共有的部分：四档设备，一种方块一种配方，都要控制柜和配电柜。
const STEP: Step = Step {
    tier: 4,
    modules: &[Module::Control, Module::Power],
    ..Step::EMPTY
};

pub(super) const PLANT: Plant = Plant {
    name: "water",
    terminal: "plant_terminal_water",
    clean: 0,
    needs: &[Need {
        capability: Capability::Exhaust,
        amount: 1,
        per: Per::Cells(CELLS_PER_FAN),
    }],
    steps: &[
        Step {
            block: "water_settler_t4",
            fluids_in: &[("waste_water", 800)],
            fluids_out: &[("settled_water", 800)],
            outputs: &[("water_sludge", 1)],
            ms: 8_000,
            power: 20,
            ..STEP
        },
        // 鼓风最费电，也最慢。
        Step {
            block: "water_aerator_t4",
            fluids_in: &[("settled_water", 800)],
            fluids_out: &[("treated_water", 800)],
            outputs: &[("water_sludge", 1)],
            ms: 16_000,
            power: 60,
            ..STEP
        },
        // 焦炭当滤料，吸住剩下的颜色和气味；四分之一的水带着盐分排走。
        Step {
            block: "water_filter_t4",
            fluids_in: &[("treated_water", 1_600)],
            inputs: &[("coke", 1)],
            fluids_out: &[("distilled_water", 1_200)],
            ms: 16_000,
            power: 40,
            ..STEP
        },
        Step {
            block: "water_press_t4",
            inputs: &[("water_sludge", 4)],
            outputs: &[("sludge_cake", 1)],
            ms: 8_000,
            power: 30,
            ..STEP
        },
        Step {
            block: "water_evaporator_t4",
            fluids_in: &[("inert_waste_liquid", 800)],
            fluids_out: &[("distilled_water", 600)],
            outputs: &[("water_sludge", 1)],
            ms: 8_000,
            power: 240,
            ..STEP
        },
    ],
};
