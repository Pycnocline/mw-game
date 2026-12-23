//! 电池厂：配料、涂布、辊压、分切、卷绕、注液、化成分容、成组，出储能柜用的二级电池组。数值都是暂定。
//!
//! 信息时代的厂（五档），要干燥房：洁净度和排风都达标才开工。进厂的是镍粉、锂盐、石墨粉、
//! 铝板、铜板（厂里轧成箔）、隔膜、钢板（做外壳）和石脑油（配电解液的溶剂）。
//! 每道工序是一种工位，摆几个就有几倍产量，旁边要摆控制柜和配电柜。时长、用料和用电都是一个工位的数。
//! 一个电池组吃 8 只电芯；电极浆料到电芯的每一步中间品都留在厂里。

use mw_mod_plant::Module;
use mw_plant_hall::{Capability, Need, Per};

use super::{Plant, Step};

/// 每台排风扇管这么多格内部空间。
const CELLS_PER_FAN: u64 = 4000;

/// 各行共有的部分：五档设备，一种方块一种配方。
const STEP: Step = Step {
    tier: 5,
    ..Step::EMPTY
};

pub(super) const PLANT: Plant = Plant {
    name: "battery",
    terminal: "plant_terminal_battery",
    clean: 1,
    needs: &[Need {
        capability: Capability::Exhaust,
        amount: 1,
        per: Per::Cells(CELLS_PER_FAN),
    }],
    steps: &[
        Step {
            block: "battery_mixer_t5",
            inputs: &[
                ("powder_nickel", 2),
                ("lithium_salt", 1),
                ("graphite_powder", 2),
            ],
            outputs: &[("electrode_slurry", 4)],
            ms: 16_000,
            power: 30,
            modules: &[Module::Control, Module::Power, Module::Loader],
            ..STEP
        },
        Step {
            block: "battery_coater_t5",
            inputs: &[
                ("electrode_slurry", 4),
                ("plate_aluminum", 1),
                ("copper_plate", 1),
            ],
            outputs: &[("wet_coil", 2)],
            ms: 8_000,
            power: 30,
            modules: &[Module::Control, Module::Power, Module::Loader],
            ..STEP
        },
        // 烘干段比涂布头慢三倍，一个涂布头配三段。
        Step {
            block: "battery_dryer_t5",
            inputs: &[("wet_coil", 2)],
            outputs: &[("electrode_coil", 2)],
            ms: 24_000,
            power: 30,
            modules: &[Module::Control, Module::Power],
            ..STEP
        },
        Step {
            block: "battery_calender_t5",
            inputs: &[("electrode_coil", 2)],
            outputs: &[("pressed_coil", 2)],
            ms: 8_000,
            power: 50,
            modules: &[Module::Control, Module::Power],
            ..STEP
        },
        Step {
            block: "battery_slitter_t5",
            inputs: &[("pressed_coil", 1)],
            outputs: &[("electrode_strip", 4)],
            ms: 4_000,
            power: 20,
            modules: &[Module::Control, Module::Power],
            ..STEP
        },
        Step {
            block: "battery_winder_t5",
            inputs: &[("electrode_strip", 2), ("separator_film", 1)],
            outputs: &[("cell_core", 1)],
            ms: 2_000,
            power: 20,
            modules: &[Module::Control, Module::Power],
            ..STEP
        },
        Step {
            block: "battery_filler_t5",
            inputs: &[("cell_core", 4), ("plate_steel", 1), ("lithium_salt", 1)],
            fluids_in: &[("naphtha", 200)],
            outputs: &[("green_cell", 4)],
            ms: 8_000,
            power: 20,
            modules: &[Module::Control, Module::Power],
            ..STEP
        },
        // 化成架：慢慢充放电分出容量。
        Step {
            block: "battery_formation_t5",
            inputs: &[("green_cell", 4)],
            outputs: &[("battery_cell", 4)],
            ms: 16_000,
            power: 50,
            modules: &[Module::Control, Module::Power],
            ..STEP
        },
        Step {
            block: "battery_packer_t5",
            inputs: &[("battery_cell", 8), ("plate_steel", 2)],
            outputs: &[("battery_pack_t2", 1)],
            ms: 8_000,
            power: 30,
            modules: &[Module::Control, Module::Power, Module::Loader],
            ..STEP
        },
    ],
};
