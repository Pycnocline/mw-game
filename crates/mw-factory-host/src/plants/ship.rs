//! 造船厂：切割、分段焊接、涂装出船体分段，船坞合拢成整条船体，舾装后下线整船。数值都是暂定。
//!
//! 电气时代的厂（四档）。喷漆有气味，所以要排风；船厂不怕灰，不要求洁净度。
//! 合拢用多少分段、舾装装哪些部件，由 [`Uses`] 从船图纸现算。
//! 发动机和核心由汽车厂供应，手工做的也收；螺旋桨和舵厂里自己做。

use mw_mod_plant::Module;
use mw_plant_hall::{Capability, Need, Per};

use super::assembly::Uses;
use super::{Plant, Step};

/// 每台排风扇管这么多格内部空间。船坞高大，比汽车厂宽松。
const CELLS_PER_FAN: u64 = 8000;
/// 下线的船。
const BOAT: &str = "boat";
/// 吊进船坞的分段。
const SECTION: &str = "hull_painted";

/// 要搬钢板、吊分段的工位用齐三种配套。
const FED: &[Module] = &[Module::Control, Module::Power, Module::Loader];
/// 只要电和控制的工位。
const WIRED: &[Module] = &[Module::Control, Module::Power];

/// 各行共有的部分：四档设备，一种方块一种配方。
const STEP: Step = Step {
    tier: 4,
    ..Step::EMPTY
};

pub(super) const PLANT: Plant = Plant {
    name: "ship",
    terminal: "plant_terminal_ship",
    clean: 0,
    needs: &[Need {
        capability: Capability::Exhaust,
        amount: 1,
        per: Per::Cells(CELLS_PER_FAN),
    }],
    // 每行都是一个工位的数。切割两个、焊接三个、涂装两个、船坞三段、舾装两段，其余各一个，
    // 就是一条配平的线：每秒一个分段，27 秒一条船。
    steps: &[
        Step {
            block: "ship_cutter_t4",
            inputs: &[("plate_steel", 8)],
            outputs: &[("hull_plate", 8)],
            ms: 8_000,
            power: 40,
            modules: FED,
            ..STEP
        },
        Step {
            block: "ship_welder_t4",
            inputs: &[("hull_plate", 8)],
            outputs: &[("hull_block", 4)],
            ms: 12_000,
            power: 45,
            modules: FED,
            ..STEP
        },
        // 喷完在同一间里烘干。
        Step {
            block: "ship_sprayer_t4",
            inputs: &[("hull_block", 4), ("paint_white", 1)],
            outputs: &[(SECTION, 4)],
            ms: 8_000,
            power: 50,
            modules: WIRED,
            ..STEP
        },
        Step {
            block: "ship_screw_t4",
            inputs: &[("copper_plate", 6)],
            outputs: &[("vehicle_propeller", 1)],
            ms: 24_000,
            power: 30,
            modules: WIRED,
            ..STEP
        },
        Step {
            block: "ship_rudder_t4",
            inputs: &[("plate_steel", 4)],
            outputs: &[("vehicle_fin", 2)],
            ms: 24_000,
            power: 20,
            modules: WIRED,
            ..STEP
        },
        Step {
            block: "ship_dock_t4",
            vehicle: (BOAT, Uses::Hull(SECTION)),
            outputs: &[("hull_joined", 1)],
            ms: 81_000,
            power: 60,
            modules: FED,
            ..STEP
        },
        Step {
            block: "ship_outfit_t4",
            inputs: &[("hull_joined", 1)],
            vehicle: (BOAT, Uses::Fittings),
            outputs: &[("vehicle_kit_boat", 1)],
            ms: 54_000,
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

    /// 下线的就是船图纸对应的整船；除了汽车厂供的发动机和核心，要的部件厂里都有工序做。
    #[test]
    fn the_yard_makes_all_but_engine_and_core() {
        let made = PLANT.steps.iter().flat_map(|s| s.outputs).map(|o| o.0);
        let made: BTreeSet<_> = made.collect();
        assert!(made.contains(mw_vehicle_plan::item_of("boat").as_str()));
        let lines = PLANT.steps.iter().filter(|s| !s.vehicle.0.is_empty());
        let wanted: BTreeSet<_> = lines
            .flat_map(|s| s.vehicle.1.goods(s.vehicle.0).unwrap())
            .map(|g| g.0)
            .filter(|key| !made.contains(key))
            .collect();
        assert_eq!(wanted, BTreeSet::from(["vehicle_core", "vehicle_engine"]));
    }
}
