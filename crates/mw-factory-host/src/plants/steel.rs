//! 钢铁厂：煤炼焦、矿炼铁、铁水吹氧成钢，再连铸、热轧。数值都是暂定。
//!
//! 与小熔炉相比：同样 3 块铁矿，熔炉出 2 锭铁，这里出 3 锭钢，还多出能发电的煤气。
//! 焦炉和高炉各出一部分煤气，厂里不用，要接出去；不接，出库缓冲满了就停炉。
//!
//! 分两种规模：`steel_` 开头的三档小机器占几格，够一间车间用；`works_` 开头的五档大设备是厂区规模，
//! 全部拆成组件，一件一道工序，靠中间料串起来，都要挨着控制柜和配电柜，收散料的还要上下料台：
//! 上料斜桥把矿和焦配成炉料，炉体出铁水炉渣混合液和荒煤气，出铁场分开铁水和炉渣，除尘器洗出煤气；
//! 转炉吹出粗钢水，钢包炉精炼；浇注段出红热板坯，切割段切断。
//! 热风炉烧自家煤气把风烧热再送进高炉，同样的矿少用四分之一的焦，多出两成铁水。
//! 三段焦炉加一座高炉产的煤气，刚好够三座热风炉烧，不用外接；哪样多了就自己停下等一等，不会互相卡死。
//! 大设备的末道是压板线的主机架，和单独使用时是同一个方块。

use mw_mod_plant::Module;
use mw_plant_hall::{Capability, Need, Per};

use super::{Plant, Step};

/// 每台排风扇管这么多格内部空间。
const CELLS_PER_FAN: u64 = 4000;

/// 各行共有的部分：三档设备，一种方块一种配方。
const STEP: Step = Step {
    tier: 3,
    ..Step::EMPTY
};

/// 厂区规模的组件。时长、用料和用电都是一件的数。
const WORKS: Step = Step {
    tier: 5,
    modules: &[Module::Control, Module::Power],
    ..Step::EMPTY
};

/// 收散料的组件，另要上下料台。
const FED: Step = Step {
    modules: &[Module::Control, Module::Power, Module::Loader],
    ..WORKS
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
            block: "works_coke_oven",
            inputs: &[("coal", 16)],
            outputs: &[("coke", 13)],
            fluids_out: &[("light_gas", 800)],
            ms: 36_000,
            power: 27,
            ..FED
        },
        Step {
            block: "works_hot_stove",
            fluids_in: &[("light_gas", 2_000)],
            fluids_out: &[("hot_blast", 4_800)],
            ms: 36_000,
            power: 20,
            ..WORKS
        },
        Step {
            block: "works_skip_hoist",
            inputs: &[("iron_ore", 48), ("coke", 12)],
            outputs: &[("furnace_burden", 12)],
            ms: 12_000,
            power: 60,
            ..FED
        },
        Step {
            block: "works_blast_furnace",
            inputs: &[("furnace_burden", 12)],
            fluids_in: &[("hot_blast", 4_800)],
            fluids_out: &[("raw_iron", 5_760), ("top_gas", 1_300)],
            ms: 12_000,
            power: 140,
            ..WORKS
        },
        Step {
            block: "works_casting_house",
            fluids_in: &[("raw_iron", 5_760)],
            outputs: &[("slag", 14)],
            fluids_out: &[("molten_iron", 5_760)],
            ms: 12_000,
            power: 50,
            ..WORKS
        },
        Step {
            block: "works_dust_catcher",
            fluids_in: &[("top_gas", 1_300)],
            fluids_out: &[("light_gas", 1_300)],
            ms: 12_000,
            power: 50,
            ..WORKS
        },
        Step {
            block: "works_converter",
            fluids_in: &[("molten_iron", 4_800), ("oxygen", 2_000)],
            fluids_out: &[("raw_steel", 4_800)],
            ms: 10_000,
            power: 150,
            ..WORKS
        },
        Step {
            block: "works_ladle_furnace",
            fluids_in: &[("raw_steel", 4_800)],
            fluids_out: &[("molten_steel", 4_800)],
            ms: 10_000,
            power: 150,
            ..WORKS
        },
        Step {
            block: "works_slab_caster",
            fluids_in: &[("molten_steel", 2_400), ("water", 2_400)],
            outputs: &[("hot_slab", 24)],
            fluids_out: &[("warm_water", 2_400)],
            ms: 5_000,
            power: 130,
            ..WORKS
        },
        Step {
            block: "works_slab_cutter",
            inputs: &[("hot_slab", 24)],
            outputs: &[("ingot_steel", 24)],
            ms: 5_000,
            power: 70,
            ..WORKS
        },
        Step {
            block: "press_t5",
            inputs: &[("ingot_steel", 24)],
            outputs: &[("plate_steel", 34)],
            ms: 5_000,
            power: 500,
            modules: &[
                Module::Control,
                Module::Power,
                Module::Stage("mill_furnace"),
                Module::Stage("mill_cooling"),
                Module::Stage("mill_coiler"),
            ],
            ..WORKS
        },
    ],
};
