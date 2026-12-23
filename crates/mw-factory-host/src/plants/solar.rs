//! 光伏厂：沙和焦炭铸成多晶硅锭，线切成片，扩散出结，印上银电极，再和玻璃、铝框层压成光伏板。数值都是暂定。
//!
//! 五档走常规片，直接出一级光伏板；六档多一道镀减反膜，用两层玻璃压成三级板，一块顶十六块一级板。
//! 铸锭比拉单晶粗，一炉出得多，所以片子便宜；晶圆厂要的单晶不能用它代替。
//! 每行是一个工位的数，都要挨着控制柜和配电柜。

use mw_mod_plant::Module;
use mw_plant_hall::{Capability, Need, Per};

use super::{Plant, Step};

/// 扩散和印刷怕灰，但不必到光刻的程度。
const CLEAN: u8 = 60;
/// 每台排风扇管这么多格内部空间：扩散炉有尾气。
const CELLS_PER_FAN: u64 = 4000;

/// 控制柜加配电柜：连续运转的炉子和切机。
const WIRED: &[Module] = &[Module::Control, Module::Power];
/// 另加上下料台：进出料频繁的台子。
const FED: &[Module] = &[Module::Control, Module::Power, Module::Loader];

const STEP: Step = Step {
    tier: 5,
    modules: WIRED,
    ..Step::EMPTY
};

pub(super) const PLANT: Plant = Plant {
    name: "solar",
    terminal: "plant_terminal_solar",
    clean: CLEAN,
    needs: &[Need {
        capability: Capability::Exhaust,
        amount: 1,
        per: Per::Cells(CELLS_PER_FAN),
    }],
    steps: &[
        Step {
            block: "pv_caster_t5",
            inputs: &[("sand", 12), ("coke", 4)],
            outputs: &[("silicon_brick", 1)],
            ms: 24_000,
            power: 200,
            ..STEP
        },
        Step {
            block: "pv_saw_t5",
            inputs: &[("silicon_brick", 1)],
            outputs: &[("solar_crystal_slice", 36)],
            ms: 12_000,
            power: 80,
            ..STEP
        },
        Step {
            block: "pv_diffuser_t5",
            inputs: &[("solar_crystal_slice", 12)],
            fluids_in: &[("oxygen", 100)],
            outputs: &[("pv_junction", 12)],
            ms: 8_000,
            power: 120,
            ..STEP
        },
        Step {
            block: "pv_printer_t5",
            inputs: &[("pv_junction", 12), ("wire_silver", 1)],
            outputs: &[("pv_cell", 12)],
            ms: 4_000,
            power: 60,
            modules: FED,
            ..STEP
        },
        Step {
            block: "pv_laminator_t5",
            inputs: &[("pv_cell", 6), ("glass", 1), ("plate_aluminum", 1)],
            outputs: &[("solar_panel_t1", 2)],
            ms: 4_000,
            power: 80,
            modules: FED,
            ..STEP
        },
        // 六档：扩散片多镀一层减反膜，电极也换成更细的栅线。
        Step {
            block: "pv_coater_t6",
            tier: 6,
            inputs: &[("pv_junction", 12)],
            fluids_in: &[("hydrogen", 200)],
            outputs: &[("pv_junction_coated", 12)],
            ms: 8_000,
            power: 200,
            ..STEP
        },
        Step {
            block: "pv_printer_t6",
            tier: 6,
            inputs: &[("pv_junction_coated", 12), ("wire_silver", 2)],
            outputs: &[("pv_cell_fine", 12)],
            ms: 4_000,
            power: 120,
            modules: FED,
            ..STEP
        },
        Step {
            block: "pv_laminator_t6",
            tier: 6,
            inputs: &[("pv_cell_fine", 24), ("glass", 4), ("plate_aluminum", 4)],
            outputs: &[("solar_panel_t3", 1)],
            ms: 8_000,
            power: 160,
            modules: FED,
            ..STEP
        },
    ],
};
