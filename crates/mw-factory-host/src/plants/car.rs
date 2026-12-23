//! 汽车厂：冲压、焊装、喷漆、烘干出车身段，三条分装线出发动机、车轮和驾驶舱，总装线下线整车。数值都是暂定。
//!
//! 电气时代的厂（四档）。喷漆怕灰又有气味，所以洁净度和排风都达标才开工。总装的用料不写在这里，
//! 由 [`Uses`] 从载具图纸现算：图纸改了，这里自动跟着变。发动机、车轮和核心也可以是手工做的，
//! 直接送进厂，分装线没建起来时照样能总装。

use mw_mod_plant::Module;
use mw_plant_hall::{Capability, Need, Per};

use super::assembly::Uses;
use super::{Plant, Step};

/// 每台排风扇管这么多格内部空间。
const CELLS_PER_FAN: u64 = 4000;
/// 总装用的车身段。
const SECTION: &str = "body_painted";

/// 要搬板料、吊大件的工位用齐三种配套。
const FED: &[Module] = &[Module::Control, Module::Power, Module::Loader];
/// 只要电和控制的工位。
const WIRED: &[Module] = &[Module::Control, Module::Power];

/// 各行共有的部分：四档设备，一种方块一种配方。
const STEP: Step = Step {
    tier: 4,
    ..Step::EMPTY
};

pub(super) const PLANT: Plant = Plant {
    name: "car",
    terminal: "plant_terminal_car",
    clean: 1,
    needs: &[Need {
        capability: Capability::Exhaust,
        amount: 1,
        per: Per::Cells(CELLS_PER_FAN),
    }],
    // 每行都是一个工位的数。冲压、焊装和总装各摆三个，其余各摆两个，就是一条完整的线。
    // 产能按“车身每秒一段”配：一套车身车间够小车线满开，剩下的料轮得到另外两条线。
    steps: &[
        Step {
            block: "car_press_t4",
            inputs: &[("plate_steel", 8)],
            outputs: &[("body_panel", 8)],
            ms: 12_000,
            power: 40,
            modules: FED,
            ..STEP
        },
        Step {
            block: "car_welder_t4",
            inputs: &[("body_panel", 8)],
            outputs: &[("body_frame", 4)],
            ms: 12_000,
            power: 35,
            modules: FED,
            ..STEP
        },
        Step {
            block: "car_sprayer_t4",
            inputs: &[("body_frame", 4), ("paint_white", 1)],
            outputs: &[("body_wet", 4)],
            ms: 8_000,
            power: 30,
            modules: WIRED,
            ..STEP
        },
        // 烘干段一次进一整批。
        Step {
            block: "car_oven_t4",
            inputs: &[("body_wet", 8)],
            outputs: &[(SECTION, 8)],
            ms: 16_000,
            power: 60,
            modules: WIRED,
            ..STEP
        },
        Step {
            block: "car_engine_line_t4",
            inputs: &[("plate_steel", 4), ("copper_plate", 2), ("gear_brass", 1)],
            outputs: &[("vehicle_engine", 1)],
            ms: 10_000,
            power: 30,
            modules: WIRED,
            ..STEP
        },
        Step {
            block: "car_tyre_press_t4",
            inputs: &[("plate_rubber", 4), ("plate_steel", 2)],
            outputs: &[("vehicle_wheel", 4)],
            ms: 20_000,
            power: 20,
            modules: WIRED,
            ..STEP
        },
        Step {
            block: "car_dash_line_t4",
            inputs: &[
                ("control_board_t3", 1),
                ("battery_pack_t1", 1),
                ("plate_plastic", 2),
            ],
            outputs: &[("vehicle_core", 1)],
            ms: 24_000,
            power: 20,
            modules: WIRED,
            ..STEP
        },
        Step {
            block: "car_final_t4",
            vehicle: ("car", Uses::Whole(SECTION)),
            outputs: &[("vehicle_kit_car", 1)],
            ms: 96_000,
            power: 40,
            modules: FED,
            ..STEP
        },
        Step {
            block: "truck_final_t4",
            vehicle: ("truck", Uses::Whole(SECTION)),
            outputs: &[("vehicle_kit_truck", 1)],
            ms: 144_000,
            power: 40,
            modules: FED,
            ..STEP
        },
        Step {
            block: "digger_final_t4",
            vehicle: ("digger", Uses::Whole(SECTION)),
            outputs: &[("vehicle_kit_digger", 1)],
            ms: 144_000,
            power: 40,
            modules: FED,
            ..STEP
        },
    ],
};

#[cfg(test)]
mod tests {
    use super::PLANT;
    use std::collections::BTreeSet;

    /// 每条总装线出的就是那张图纸对应的整车，要的部件厂里都有工序做，只有玻璃从外面来。
    #[test]
    fn every_line_builds_its_own_vehicle() {
        let made: BTreeSet<_> = PLANT.steps.iter().flat_map(|s| s.outputs).collect();
        let made: BTreeSet<_> = made.into_iter().map(|o| o.0).collect();
        let lines: Vec<_> = PLANT
            .steps
            .iter()
            .filter(|s| !s.vehicle.0.is_empty())
            .collect();
        assert_eq!(lines.len(), 3);
        for line in lines {
            assert_eq!(line.outputs[0].0, mw_vehicle_plan::item_of(line.vehicle.0));
            for (key, _) in line.vehicle.1.goods(line.vehicle.0).unwrap() {
                assert!(key == "glass" || made.contains(key), "{key}");
            }
        }
    }
}
