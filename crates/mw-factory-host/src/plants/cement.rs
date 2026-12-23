//! 水泥厂：破碎、生料磨、预热、回转窑、篦冷、磨成水泥，再浇成混凝土。数值都是暂定。
//!
//! 蒸汽时代的厂（三档）。磨和窑扬尘，所以要排风。进厂的是石灰岩、黏土和煤，出厂的是水泥；
//! 厂里摆了预制件成型台时，水泥就地配上沙和碎石出混凝土，沙石只要直接合成的一半。中间料全留在厂里。
//! 回转窑最慢，两座窑才吃得满一台生料磨。

use mw_mod_plant::Module;
use mw_plant_hall::{Capability, Need, Per};

use super::{Plant, Step};

/// 每台排风扇管这么多格内部空间。
const CELLS_PER_FAN: u64 = 4000;

/// 控制柜加配电柜：连续运转的磨和窑。
const DRIVEN: &[Module] = &[Module::Control, Module::Power];
/// 三样都要：进出料的两头。
const FULL: &[Module] = &[Module::Control, Module::Power, Module::Loader];

/// 各行共有的部分：三档设备。
const STEP: Step = Step {
    tier: 3,
    modules: DRIVEN,
    ..Step::EMPTY
};

pub(super) const PLANT: Plant = Plant {
    name: "cement",
    terminal: "plant_terminal_cement",
    clean: 0,
    needs: &[Need {
        capability: Capability::Exhaust,
        amount: 1,
        per: Per::Cells(CELLS_PER_FAN),
    }],
    steps: &[
        Step {
            block: "cement_crusher_t3",
            inputs: &[("limestone", 6), ("clay", 2)],
            outputs: &[("cement_feed", 8)],
            ms: 4_000,
            power: 30,
            modules: FULL,
            ..STEP
        },
        Step {
            block: "cement_raw_mill_t3",
            inputs: &[("cement_feed", 8)],
            outputs: &[("raw_meal", 8)],
            ms: 8_000,
            power: 50,
            ..STEP
        },
        Step {
            block: "cement_preheater_t3",
            inputs: &[("raw_meal", 8)],
            outputs: &[("hot_meal", 8)],
            ms: 8_000,
            power: 20,
            ..STEP
        },
        Step {
            block: "cement_kiln_t3",
            inputs: &[("hot_meal", 8), ("coal", 2)],
            outputs: &[("clinker_hot", 6)],
            ms: 16_000,
            power: 60,
            ..STEP
        },
        Step {
            block: "cement_cooler_t3",
            inputs: &[("clinker_hot", 6)],
            outputs: &[("clinker", 6)],
            ms: 8_000,
            power: 20,
            ..STEP
        },
        Step {
            block: "cement_finish_mill_t3",
            inputs: &[("clinker", 6)],
            outputs: &[("cement", 8)],
            ms: 8_000,
            power: 50,
            ..STEP
        },
        Step {
            block: "cement_caster_t3",
            inputs: &[("cement", 4), ("sand", 4), ("cobble", 4)],
            outputs: &[("concrete", 32)],
            ms: 8_000,
            power: 30,
            modules: FULL,
            ..STEP
        },
    ],
};
