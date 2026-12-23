//! 铜冶炼厂：闪速熔炼出铜锍，转炉吹成粗铜，阳极炉精炼浇成阳极板，电解槽析出阴极铜，
//! 再连铸成锭，拉线、压板、制箔、轧排。数值都是暂定。
//!
//! 同样 8 块铜矿，熔炉出 8 锭，这里出 12 锭，还回收 2 份硫磺。电解最慢，按槽计产：
//! 一个槽一台设备，摆 12 个槽刚好吃满一套熔炼，拆一个只少一份。

use mw_mod_plant::Module;
use mw_plant_hall::{Capability, Need, Per};

use super::{Plant, Step};

/// 每台排风扇管这么多格内部空间。熔炼的烟气和电解的酸雾比炼钢重。
const CELLS_PER_FAN: u64 = 3000;

/// 各行共有的部分：四档设备，一种方块一种配方。
const STEP: Step = Step {
    tier: 4,
    ..Step::EMPTY
};

pub(super) const PLANT: Plant = Plant {
    name: "copper",
    terminal: "plant_terminal_copper",
    clean: 0,
    needs: &[Need {
        capability: Capability::Exhaust,
        amount: 1,
        per: Per::Cells(CELLS_PER_FAN),
    }],
    steps: &[
        // 反应塔把矿和熔剂喷进去烧成熔体，落进沉淀池分层：铜锍沉底，炉渣浮上。
        Step {
            block: "copper_flash_shaft_t4",
            modules: &[Module::Control, Module::Power, Module::Loader],
            inputs: &[("copper_ore", 8), ("sand", 2)],
            fluids_in: &[("oxygen", 400)],
            outputs: &[("copper_charge", 8)],
            ms: 8_000,
            power: 120,
            ..STEP
        },
        Step {
            block: "copper_flash_settler_t4",
            modules: &[Module::Control],
            inputs: &[("copper_charge", 8)],
            outputs: &[("copper_matte", 12), ("slag", 4)],
            ms: 8_000,
            power: 40,
            ..STEP
        },
        Step {
            block: "copper_converter_t4",
            modules: &[Module::Control, Module::Power],
            inputs: &[("copper_matte", 12)],
            fluids_in: &[("oxygen", 300)],
            outputs: &[("blister_copper", 12), ("sulfur", 2)],
            ms: 8_000,
            power: 80,
            ..STEP
        },
        Step {
            block: "copper_anode_furnace_t4",
            modules: &[Module::Control],
            inputs: &[("blister_copper", 12), ("coal", 1)],
            fluids_out: &[("molten_copper", 1_200)],
            ms: 8_000,
            power: 60,
            ..STEP
        },
        Step {
            block: "copper_anode_wheel_t4",
            modules: &[Module::Control, Module::Loader],
            fluids_in: &[("molten_copper", 1_200), ("water", 600)],
            outputs: &[("copper_anode", 12)],
            ms: 8_000,
            power: 40,
            ..STEP
        },
        Step {
            block: "copper_cell_t4",
            modules: &[Module::Control, Module::Power],
            inputs: &[("copper_anode", 2)],
            outputs: &[("copper_cathode", 2)],
            ms: 16_000,
            power: 60,
            ..STEP
        },
        Step {
            block: "copper_rod_caster_t4",
            modules: &[Module::Control, Module::Power, Module::Loader],
            inputs: &[("copper_cathode", 12)],
            outputs: &[("copper_ingot", 12)],
            ms: 8_000,
            power: 80,
            ..STEP
        },
        Step {
            block: "copper_wire_mill_t4",
            modules: &[Module::Control, Module::Power],
            inputs: &[("copper_ingot", 2)],
            outputs: &[("wire", 5)],
            ms: 4_000,
            power: 50,
            ..STEP
        },
        Step {
            block: "copper_plate_mill_t4",
            modules: &[Module::Control, Module::Power],
            inputs: &[("copper_ingot", 4)],
            outputs: &[("copper_plate", 5)],
            ms: 8_000,
            power: 60,
            ..STEP
        },
        Step {
            block: "copper_foil_drum_t4",
            modules: &[Module::Control, Module::Power],
            inputs: &[("copper_ingot", 1)],
            outputs: &[("copper_foil", 8)],
            ms: 4_000,
            power: 70,
            ..STEP
        },
        Step {
            block: "copper_busbar_press_t4",
            modules: &[Module::Control, Module::Power],
            inputs: &[("copper_ingot", 4)],
            outputs: &[("copper_busbar", 2)],
            ms: 8_000,
            power: 60,
            ..STEP
        },
    ],
};
