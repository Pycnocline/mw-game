//! 右键一个部件看到的东西：所在机组现在怎样，加上这一件自己管的读数。只读，不参与运转。

use crate::client::Plant;
use crate::device::Ids;
use crate::ports::Role;
use crate::site::PowerPlantSite;
use crate::status::PlantStatus;
use mw_structure::power_plants::PlantPart;
use mw_world::body::turned;
use mw_world::{BlockAccess, BlockPos};

/// 部件自己的一项读数。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gauge {
    /// 进汽量设定（毫升/秒）。
    Valve,
    /// 进汽口里现存的蒸汽（毫升）。
    SteamHeld,
    /// 冷凝水出口还放得下（毫升）。
    CondensateRoom,
    /// 最近一秒出力（单位/秒）。
    Output,
    /// 现在产汽（毫升/秒）。
    SteamMade,
    /// 进水口里现存的水（毫升）。
    WaterHeld,
    /// 进料口里等着装的件数。
    Waiting,
    /// 出料口里等着运走的件数。
    Ready,
}

/// 一个部件的现状。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PartView {
    /// 哪种部件。
    pub part: PlantPart,
    /// 所在机组的现状；没装进成形的机组为 `None`。
    pub status: Option<PlantStatus>,
    /// 这一件自己的读数。
    pub gauges: Vec<(Gauge, u64)>,
}

impl PowerPlantSite {
    /// 控制器在 `pos` 的设备缺的第一种部件，和该装的那一格；不缺为 `None`。
    pub fn missing_part(&self, pos: BlockPos) -> Option<(PlantPart, BlockPos)> {
        let rows = self.plants.rows.read().unwrap_or_else(|e| e.into_inner());
        let plant = rows.get(&pos)?;
        let part = plant.kind.missing(&plant.ports)?;
        let here = |at: &BlockPos| {
            plant
                .ports
                .list()
                .any(|(r, p)| r == Role::Part(part) && p == *at)
        };
        let slot = |&s: &[i32; 3]| pos.offset(turned(s, plant.turn));
        let empty = part.slots().iter().map(slot).find(|at| !here(at))?;
        Some((part, empty))
    }

    /// `pos` 处是部件方块时给出它的现状。
    pub fn part_view(&self, world: &dyn BlockAccess, pos: BlockPos) -> Option<PartView> {
        let Role::Part(part) = self.port_blocks.role(world.block(pos)?)? else {
            return None;
        };
        let rows = self.plants.rows.read().unwrap_or_else(|e| e.into_inner());
        let here = |plant: &&Plant| plant.ports.list().any(|(_, p)| p == pos);
        let found = rows.values().find(here);
        Some(PartView {
            part,
            status: found.map(|p| p.status(&self.plants.ids)),
            gauges: found.map_or_else(Vec::new, |p| gauges(part, p, &self.plants.ids)),
        })
    }
}

fn gauges(part: PlantPart, plant: &Plant, ids: &Ids) -> Vec<(Gauge, u64)> {
    let ports = &plant.ports;
    let fluid = |key: &str| ids.fluid(key).unwrap_or(u32::MAX);
    let waiting = |key: &str| {
        let held = ids.item(key).map(|i| ports.items_in(Role::ItemIn, i));
        (Gauge::Waiting, u64::from(held.unwrap_or(0)))
    };
    let ready = |key: &str| {
        let held = ids.item(key).map(|i| ports.items_out(Role::ItemOut, i));
        (Gauge::Ready, u64::from(held.unwrap_or(0)))
    };
    let valve = plant.device.valve_range().map(|v| (Gauge::Valve, v.0));
    match part {
        PlantPart::TurbineHp => {
            let held = u64::from(ports.fluid_in(Role::SteamIn, fluid("steam")));
            valve
                .into_iter()
                .chain([(Gauge::SteamHeld, held)])
                .collect()
        }
        PlantPart::TurbineLp => {
            let room = ports.fluid_space(Role::Condensate, fluid("water"));
            vec![(Gauge::CondensateRoom, u64::from(room))]
        }
        PlantPart::TurbineGenerator | PlantPart::TurbineExciter => {
            vec![(Gauge::Output, plant.meter.rate())]
        }
        PlantPart::RodDrive => {
            let made = (Gauge::SteamMade, plant.device.steam_ml_s());
            valve.into_iter().chain([made]).collect()
        }
        PlantPart::Refueler => vec![waiting("fission_rod_fresh")],
        PlantPart::BasinPump => {
            let held = u64::from(ports.fluid_in(Role::FluidIn, fluid("water")));
            vec![(Gauge::WaterHeld, held)]
        }
        PlantPart::BasinHoist => vec![waiting("fission_rod_spent"), ready("fission_rod_cooled")],
        PlantPart::StoreCrane => vec![waiting("fission_rod_cooled"), ready("fission_rod_aged")],
        PlantPart::BoilerFirebox => vec![(Gauge::SteamMade, plant.device.steam_ml_s())],
        PlantPart::BoilerTank => {
            let held = u64::from(ports.fluid_in(Role::FluidIn, fluid("water")));
            vec![(Gauge::WaterHeld, held)]
        }
    }
}
