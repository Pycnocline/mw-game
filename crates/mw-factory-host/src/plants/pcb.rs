//! 电路板与贴片厂：铜箔和树脂板压合成基板，钻孔、蚀刻、阻焊、贴片、回流焊、检测，出控制板。数值都是暂定。
//!
//! 后工业时代的厂（四档），板子怕灰，工序又有气味，所以洁净度和排风都达标才开工。四档出单面的控制板，
//! 供汽车厂的驾驶舱线；五档换工艺：焊好的板翻面再贴成品芯片，出五档主板。铜箔正路来自铜厂，
//! 没建铜厂时用压箔机拿铜板慢慢压。设备按工位拼装，蚀刻线和回流焊炉一节算一个工位。

use mw_mod_plant::Module;
use mw_plant_hall::{Capability, Need, Per};

use super::{Plant, Step};

/// 每台排风扇管这么多格内部空间。
const CELLS_PER_FAN: u64 = 4000;
/// 防静电厂房的最低洁净度，和封装厂一样。
const CLEAN: u8 = 80;

/// 各行共有的部分：四档设备，一种方块一种配方。
const STEP: Step = Step {
    tier: 4,
    ..Step::EMPTY
};

pub(super) const PLANT: Plant = Plant {
    name: "pcb",
    terminal: "plant_terminal_pcb",
    clean: CLEAN,
    needs: &[Need {
        capability: Capability::Exhaust,
        amount: 1,
        per: Per::Cells(CELLS_PER_FAN),
    }],
    steps: &[
        // 替代来源，故意比铜厂慢得多。
        Step {
            block: "pcb_foil_mill_t4",
            inputs: &[("copper_plate", 2)],
            outputs: &[("copper_foil", 8)],
            ms: 16_000,
            power: 60,
            modules: &[Module::Power, Module::Loader],
            ..STEP
        },
        Step {
            block: "pcb_press_t4",
            inputs: &[("copper_foil", 8), ("plate_resin", 4)],
            outputs: &[("pcb_laminate", 4)],
            ms: 4_000,
            power: 100,
            modules: &[Module::Control, Module::Power, Module::Loader],
            ..STEP
        },
        Step {
            block: "pcb_drill_t4",
            inputs: &[("pcb_laminate", 4)],
            outputs: &[("pcb_drilled", 4)],
            ms: 4_000,
            power: 60,
            modules: &[Module::Control],
            ..STEP
        },
        Step {
            block: "pcb_etcher_t4",
            inputs: &[("pcb_drilled", 4)],
            fluids_in: &[("sulfur_solution", 100)],
            outputs: &[("pcb_etched", 4)],
            ms: 8_000,
            power: 30,
            modules: &[Module::Control, Module::Power],
            ..STEP
        },
        Step {
            block: "pcb_printer_t4",
            inputs: &[("pcb_etched", 4), ("powder_resin", 1)],
            outputs: &[("pcb_masked", 4)],
            ms: 4_000,
            power: 40,
            modules: &[Module::Control],
            ..STEP
        },
        Step {
            block: "pcb_mounter_t4",
            inputs: &[("pcb_masked", 4), ("wire", 8)],
            outputs: &[("pcb_mounted", 4)],
            ms: 6_000,
            power: 80,
            modules: &[Module::Control, Module::Loader],
            ..STEP
        },
        Step {
            block: "pcb_reflow_t4",
            inputs: &[("pcb_mounted", 4)],
            fluids_in: &[("molten_tin", 40)],
            outputs: &[("pcb_soldered", 4)],
            ms: 16_000,
            power: 60,
            modules: &[Module::Control, Module::Power],
            ..STEP
        },
        // 光学检测故意做得慢：装了五档的贴片机后，它顾不过来的焊接板才轮得到主板线，单面板照样出。
        Step {
            block: "pcb_tester_t4",
            inputs: &[("pcb_soldered", 4)],
            outputs: &[("control_board_t3", 4)],
            ms: 16_000,
            power: 20,
            modules: &[Module::Control],
            ..STEP
        },
        Step {
            block: "pcb_mounter_t5",
            inputs: &[("pcb_soldered", 4), ("ic_g2", 4), ("plate_titanium", 2)],
            outputs: &[("pcb_chipped", 4)],
            ms: 6_000,
            power: 120,
            tier: 5,
            modules: &[Module::Control],
            ..STEP
        },
        Step {
            block: "pcb_tester_t5",
            inputs: &[("pcb_chipped", 4)],
            outputs: &[("control_board_t5", 8)],
            ms: 4_000,
            power: 40,
            tier: 5,
            modules: &[Module::Control],
            ..STEP
        },
    ],
};
