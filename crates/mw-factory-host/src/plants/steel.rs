//! 钢铁厂：煤炼焦、矿炼铁、铁水吹氧成钢，再连铸、热轧。数值都是暂定。
//!
//! 与小熔炉相比：同样 3 块铁矿，熔炉出 2 锭铁，这里出 3 锭钢，还多出能发电的煤气。
//! 焦炉和高炉各出一部分煤气，厂里不用，要接出去；不接，出库缓冲满了就停炉。
//!
//! 分两种规模：`steel_` 开头的三档小机器占几格，够一间车间用；`works_` 开头的五档大设备是厂区规模，
//! 多一道热风炉：烧自家煤气把风烧热再送进高炉，同样的矿少用四分之一的焦，多出两成铁水。
//! 一座焦炉组加一座高炉产的煤气，刚好够一座热风炉组烧，不用外接；哪样多了就自己停下等一等，不会互相卡死。
//! 大设备的末道是压板线的主机架，和单独使用时是同一个方块。

use mw_plant_hall::{Capability, Need, Per};

use super::{Plant, Step};

/// 每台排风扇管这么多格内部空间。
const CELLS_PER_FAN: u64 = 4000;

/// 各行共有的部分：三档设备，一种方块一种配方。
const STEP: Step = Step {
    tier: 3,
    ..Step::EMPTY
};

/// 厂区规模的大设备。
const WORKS: Step = Step {
    tier: 5,
    ..Step::EMPTY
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
        Step {
            block: "works_coke_ovens",
            inputs: &[("coal", 32)],
            outputs: &[("coke", 26)],
            fluids_out: &[("light_gas", 1_600)],
            ms: 24_000,
            power: 80,
            ..WORKS
        },
        Step {
            block: "works_hot_stoves",
            fluids_in: &[("light_gas", 2_000)],
            fluids_out: &[("hot_blast", 4_800)],
            ms: 12_000,
            power: 60,
            ..WORKS
        },
        Step {
            block: "works_blast_furnace",
            inputs: &[("iron_ore", 48), ("coke", 12)],
            fluids_in: &[("hot_blast", 4_800)],
            outputs: &[("slag", 14)],
            fluids_out: &[("molten_iron", 5_760), ("light_gas", 1_300)],
            ms: 12_000,
            power: 300,
            ..WORKS
        },
        Step {
            block: "works_converter",
            fluids_in: &[("molten_iron", 4_800), ("oxygen", 2_000)],
            fluids_out: &[("molten_steel", 4_800)],
            ms: 10_000,
            power: 300,
            ..WORKS
        },
        Step {
            block: "works_slab_caster",
            fluids_in: &[("molten_steel", 2_400), ("water", 2_400)],
            outputs: &[("ingot_steel", 24)],
            fluids_out: &[("warm_water", 2_400)],
            ms: 5_000,
            power: 200,
            ..WORKS
        },
        Step {
            block: "press_t5",
            inputs: &[("ingot_steel", 24)],
            outputs: &[("plate_steel", 34)],
            ms: 5_000,
            power: 500,
            ..WORKS
        },
    ],
};
