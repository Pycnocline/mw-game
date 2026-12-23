//! 铝厂：碱液溶出铝土矿，分解、焙烧出氧化铝，电解成铝水，铸锭后轧板、挤杆。数值都是暂定。
//!
//! 电气时代的厂（四档）。电解槽冒烟又发热，所以要排风。进厂的是铝土矿、碱块、水和焦炭（做阳极），
//! 出厂的是铝板和铝杆；中间的铝酸钠浆、氢氧化铝、氧化铝、铝水和铝锭都留在厂里。
//! 电解槽是最费电的一段，一排四台才喂得满一台铸锭机。每道工序是一个工位，挨着各厂共用的控制柜、
//! 配电柜和上下料台才开工，摆几个工位就几倍产量。

use mw_mod_plant::Module;
use mw_plant_hall::{Capability, Need, Per};

use super::{Plant, Step};

/// 每台排风扇管这么多格内部空间。
const CELLS_PER_FAN: u64 = 4000;

/// 各行共有的部分：四档设备，一种方块一种配方。
const STEP: Step = Step {
    tier: 4,
    ..Step::EMPTY
};

pub(super) const PLANT: Plant = Plant {
    name: "alum",
    terminal: "plant_terminal_alum",
    clean: 0,
    needs: &[Need {
        capability: Capability::Exhaust,
        amount: 1,
        per: Per::Cells(CELLS_PER_FAN),
    }],
    steps: &[
        Step {
            block: "alum_digester_t4",
            modules: &[Module::Control, Module::Power, Module::Loader],
            inputs: &[("ore_bauxite", 8), ("lye", 1)],
            fluids_in: &[("water", 400)],
            outputs: &[("alum_liquor", 8)],
            ms: 4_000,
            power: 80,
            ..STEP
        },
        Step {
            block: "alum_precipitator_t4",
            modules: &[Module::Control, Module::Power],
            inputs: &[("alum_liquor", 8)],
            outputs: &[("alum_hydroxide", 4)],
            ms: 4_000,
            power: 40,
            ..STEP
        },
        Step {
            block: "alum_calciner_t4",
            modules: &[Module::Control, Module::Power],
            inputs: &[("alum_hydroxide", 4)],
            outputs: &[("alumina", 4)],
            ms: 4_000,
            power: 120,
            ..STEP
        },
        Step {
            block: "alum_cell_t4",
            modules: &[Module::Control, Module::Power],
            inputs: &[("alumina", 4), ("coke", 1)],
            fluids_out: &[("molten_aluminum", 400)],
            ms: 16_000,
            power: 300,
            ..STEP
        },
        Step {
            block: "alum_caster_t4",
            modules: &[Module::Control, Module::Power],
            fluids_in: &[("molten_aluminum", 400)],
            outputs: &[("ingot_aluminum", 4)],
            ms: 4_000,
            power: 40,
            ..STEP
        },
        Step {
            block: "alum_mill_t4",
            modules: &[Module::Control, Module::Power, Module::Loader],
            inputs: &[("ingot_aluminum", 4)],
            outputs: &[("plate_aluminum", 4)],
            ms: 8_000,
            power: 100,
            ..STEP
        },
        Step {
            block: "alum_press_t4",
            modules: &[Module::Control, Module::Power],
            inputs: &[("ingot_aluminum", 2)],
            outputs: &[("rod_aluminum", 4)],
            ms: 4_000,
            power: 80,
            ..STEP
        },
    ],
};
