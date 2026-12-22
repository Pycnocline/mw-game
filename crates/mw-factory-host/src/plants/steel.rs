//! 钢铁厂：煤炼焦、矿炼铁、铁水吹氧成钢，再连铸、热轧。数值都是暂定。
//!
//! 与小熔炉相比：同样 3 块铁矿，熔炉出 2 锭铁，这里出 3 锭钢，还多出能发电的煤气。
//! 焦炉和高炉各出一部分煤气，厂里不用，要接出去；不接，出库缓冲满了就停炉。

use mw_plant_hall::{Capability, Need, Per};

use super::{Plant, Step};

/// 每台排风扇管这么多格内部空间。
const CELLS_PER_FAN: u64 = 400;

/// 各行共有的部分：三档设备，一种方块一种配方。
const STEP: Step = Step {
    block: "",
    recipe: 1,
    tier: 3,
    inputs: &[],
    fluids_in: &[],
    outputs: &[],
    fluids_out: &[],
    ms: 0,
    power: 0,
    graded: false,
};

pub(super) const PLANT: Plant = Plant {
    name: "steel",
    terminal: "plant_terminal_steel",
    clean: 0,
    needs: &[Need {
        capability: Capability::Exhaust,
        amount: 1,
        per: Per::Cells(CELLS_PER_FAN),
    }],
    steps: &[
        Step {
            block: "steel_coke_oven_t3",
            inputs: &[("coal", 4)],
            outputs: &[("coke", 3)],
            fluids_out: &[("light_gas", 200)],
            ms: 12_000,
            power: 10,
            ..STEP
        },
        Step {
            block: "steel_blast_furnace_t3",
            inputs: &[("iron_ore", 6), ("coke", 2)],
            outputs: &[("slag", 2)],
            fluids_out: &[("molten_iron", 600), ("light_gas", 400)],
            ms: 12_000,
            power: 40,
            ..STEP
        },
        Step {
            block: "steel_converter_t3",
            fluids_in: &[("molten_iron", 600), ("oxygen", 300)],
            fluids_out: &[("molten_steel", 600)],
            ms: 8_000,
            power: 60,
            ..STEP
        },
        Step {
            block: "steel_strand_caster_t3",
            fluids_in: &[("molten_steel", 300), ("water", 300)],
            outputs: &[("ingot_steel", 3)],
            fluids_out: &[("warm_water", 300)],
            ms: 4_000,
            power: 40,
            ..STEP
        },
        Step {
            block: "steel_rolling_mill_t3",
            inputs: &[("ingot_steel", 3)],
            outputs: &[("plate_steel", 4)],
            ms: 3_000,
            power: 80,
            ..STEP
        },
    ],
};
