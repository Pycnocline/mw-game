//! 炼油化工厂：原油分馏、裂解、重整、聚合，用不完的轻气上火炬。数值都是暂定。
//!
//! 分馏的切分与 `chemistry.md` 和单机的分馏塔一致：1000 毫升原油出轻气 100、石脑油 300、
//! 轻油 250、残油 350，残油再分出重油 250、沥青 100。重整出的氢正好够裂解掉重油。
//! 火炬一次要攒 2000 毫升轻气，聚合釜一次只要 1000：有催化剂时气先进釜，多出来的才烧。
//! 每种设备是一个工位，控制柜、配电柜、加热炉、冷凝器、泵组和上下料台单独摆，挨着才开工。
//! 任何一种产物的缓冲满了，出它的设备停，料不丢。
//! 橡胶、溶剂药液和涂料是支线：橡胶和抽提吃石脑油，调漆吃溶剂（装了调漆机溶剂就不出门）。

use mw_mod_plant::Module;
use mw_plant_hall::{Capability, Need, Per};

use super::{Plant, Step};

/// 每台排风扇管这么多格内部空间。炼化装置要防爆排风，比钢铁厂密。
const CELLS_PER_FAN: u64 = 4000;

/// 要加热进料的塔和炉：塔外还有加热炉、冷凝器和泵组。
const HEATED: &[Module] = &[
    Module::Control,
    Module::Power,
    Module::Furnace,
    Module::Cooler,
    Module::Pump,
];
/// 只要冷凝和输送的设备。
const COOLED: &[Module] = &[Module::Control, Module::Power, Module::Cooler, Module::Pump];
/// 出固体料的聚合釜。
const PELLETS: &[Module] = &[
    Module::Control,
    Module::Power,
    Module::Cooler,
    Module::Pump,
    Module::Loader,
];
/// 进出固体料的支线设备。
const SOLIDS: &[Module] = &[Module::Control, Module::Power, Module::Pump, Module::Loader];

/// 各行共有的部分：四档设备，一种方块一种配方。
const STEP: Step = Step {
    tier: 4,
    ..Step::EMPTY
};

pub(super) const PLANT: Plant = Plant {
    name: "refinery",
    terminal: "plant_terminal_refinery",
    clean: 0,
    needs: &[Need {
        capability: Capability::Exhaust,
        amount: 1,
        per: Per::Cells(CELLS_PER_FAN),
    }],
    steps: &[
        Step {
            block: "refinery_atmos_tower_t4",
            modules: HEATED,
            fluids_in: &[("crude_oil", 1000)],
            fluids_out: &[
                ("light_gas", 100),
                ("naphtha", 300),
                ("light_oil", 250),
                ("residue_k3", 350),
            ],
            ms: 8_000,
            power: 80,
            ..STEP
        },
        Step {
            block: "refinery_vacuum_tower_t4",
            modules: HEATED,
            fluids_in: &[("residue_k3", 350)],
            fluids_out: &[("heavy_oil", 250), ("bitumen", 100)],
            ms: 8_000,
            power: 80,
            ..STEP
        },
        Step {
            block: "refinery_cracker_t4",
            modules: HEATED,
            fluids_in: &[("heavy_oil", 500), ("hydrogen", 100)],
            fluids_out: &[("light_oil", 600)],
            ms: 12_000,
            power: 60,
            ..STEP
        },
        Step {
            block: "refinery_reformer_t4",
            modules: COOLED,
            fluids_in: &[("naphtha", 600)],
            fluids_out: &[("fuel_oil", 500), ("hydrogen", 100)],
            ms: 12_000,
            power: 60,
            ..STEP
        },
        Step {
            block: "refinery_polymerizer_t4",
            modules: PELLETS,
            inputs: &[("catalyst", 1)],
            fluids_in: &[("light_gas", 1000)],
            outputs: &[("powder_plastic", 5), ("plate_plastic", 5)],
            ms: 12_000,
            power: 60,
            ..STEP
        },
        // 下面三条支线都从石脑油起头：装了就和重整反应器分石脑油。
        Step {
            block: "refinery_rubber_reactor_t4",
            modules: SOLIDS,
            inputs: &[("powder_sulfur", 1)],
            fluids_in: &[("naphtha", 400)],
            outputs: &[("plate_rubber", 4)],
            ms: 12_000,
            power: 60,
            ..STEP
        },
        Step {
            block: "refinery_extractor_t4",
            modules: COOLED,
            fluids_in: &[("naphtha", 400)],
            fluids_out: &[("solvent", 300)],
            ms: 8_000,
            power: 60,
            ..STEP
        },
        Step {
            block: "refinery_paint_mixer_t4",
            modules: SOLIDS,
            inputs: &[("powder_quartz", 1)],
            fluids_in: &[("solvent", 300)],
            outputs: &[("paint_white", 8)],
            ms: 8_000,
            power: 40,
            ..STEP
        },
        Step {
            block: "refinery_flare_t4",
            fluids_in: &[("light_gas", 2000)],
            ms: 4_000,
            power: 5,
            // 火炬不用配电柜：控制柜点火，泵组送气。
            modules: &[Module::Control, Module::Pump],
            ..STEP
        },
    ],
};
