//! 封装厂：裸片焊上引线框，连线、塑封、切筋测试，成为成品芯片。数值都是暂定。
//!
//! 每代换一种工艺：二代打铜线再塑封，三代翻面直接焊上，四代两枚裸片叠成一枚。
//! 每行是一个工位的数，都要挨着控制柜和配电柜。

use mw_mod_plant::Module;

use super::{Plant, Step};

/// 贴片和键合怕灰，但比光刻宽松。
const CLEAN: u8 = 80;

const STEP: Step = Step {
    recipe: 1,
    tier: 5,
    power: 60,
    modules: &[Module::Control, Module::Power],
    ..Step::EMPTY
};

pub(super) const PLANT: Plant = Plant {
    name: "pack",
    terminal: "plant_terminal_pack",
    clean: CLEAN,
    needs: &[],
    steps: &[
        Step {
            block: "frame_stamper_t5",
            inputs: &[("copper_plate", 1)],
            outputs: &[("lead_frame", 8)],
            ms: 2_000,
            ..STEP
        },
        Step {
            block: "die_bonder_t5",
            inputs: &[("chip_g2", 4), ("lead_frame", 4)],
            fluids_in: &[("molten_tin", 20)],
            outputs: &[("ic_mounted", 4)],
            ms: 4_000,
            ..STEP
        },
        Step {
            block: "wire_bonder_t5",
            inputs: &[("ic_mounted", 4), ("wire", 1)],
            outputs: &[("ic_wired", 4)],
            ms: 6_000,
            ..STEP
        },
        Step {
            block: "mold_press_t5",
            inputs: &[("ic_wired", 8), ("sand", 1)],
            fluids_in: &[("naphtha", 100)],
            outputs: &[("ic_molded", 8)],
            ms: 6_000,
            ..STEP
        },
        Step {
            block: "trim_tester_t5",
            inputs: &[("ic_molded", 4)],
            outputs: &[("ic_g2", 4)],
            ms: 2_000,
            ..STEP
        },
        Step {
            block: "flip_bonder_t6",
            inputs: &[("chip_g3", 4), ("lead_frame", 4)],
            fluids_in: &[("molten_tin", 40)],
            outputs: &[("ic_g3", 4)],
            ms: 6_000,
            tier: 6,
            power: 120,
            ..STEP
        },
        Step {
            block: "stack_bonder_t7",
            inputs: &[("chip_g4", 8), ("lead_frame", 4)],
            fluids_in: &[("molten_tin", 80)],
            outputs: &[("ic_g4", 4)],
            ms: 8_000,
            tier: 7,
            power: 240,
            ..STEP
        },
    ],
};
