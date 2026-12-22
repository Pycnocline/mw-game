//! 远远就看得到的运转景象：大堆芯水池随功率发蓝光，冷却塔按附近汽轮机的出力冒白汽，
//! 整机汽轮机组的叶轮按自己的出力转，大堆芯有燃料棒进出时池沿上的换料桥走动。
//!
//! 只读设备状态，不影响运转，不进存档。

use crate::client::{Outlet, Plant};
use crate::kind::Kind;
use crate::pool::FULL_STEAM_ML_S;
use crate::site::PowerPlantSite;
use crate::station::near;
use mw_world::spectacle::{Spectacle, SpectacleKind};
use mw_world::{BlockAccess, BlockPos, AIR};
use std::collections::BTreeMap;

/// 冷却塔汽口方块：连成一片算一个口。
pub const PLUME_BLOCK: &str = "base:cooling_tower";

/// 水池蓝光的半径（格），正好盖住池水。
const POOL_RADIUS: u8 = 9;
/// 格架顶层比池底高几格。
const GRID_TOP: i32 = 3;
/// 强弱分几级。分级后才下发，出力小幅跳动不会让联机反复重发区块。
const LEVELS: u64 = 20;

/// `part / whole` 归到最近的一级，返回千分之几；有一点就不归零。
fn level(part: u64, whole: u64) -> u16 {
    if part == 0 || whole == 0 {
        return 0;
    }
    let step = (part.min(whole) * LEVELS + whole / 2) / whole;
    (step.max(1) * 1000 / LEVELS) as u16
}

impl PowerPlantSite {
    /// 现在看得到的景象，停着的也列出来，强弱为 0。
    pub fn spectacles(&self, world: &dyn BlockAccess) -> Vec<Spectacle> {
        let rows = self.plants.rows.read().unwrap_or_else(|e| e.into_inner());
        let pools = rows
            .values()
            .filter(|p| p.kind == Kind::Pool)
            .filter_map(|p| pool_glow(p, world));
        let mouths = self.mouths.groups().iter();
        let rotors = rows.iter().filter(|(_, p)| p.kind == Kind::GrandTurbine);
        let bridges = rows.iter().filter(|(_, p)| p.kind == Kind::Pool);
        pools
            .chain(bridges.map(|(at, p)| bridge(*at, p)))
            .chain(rotors.map(|(at, p)| rotor(*at, p)))
            .chain(mouths.map(|m| plume(m, &rows)))
            .collect()
    }
}

fn pool_glow(plant: &Plant, world: &dyn BlockAccess) -> Option<Spectacle> {
    let span = |axis: fn(&BlockPos) -> i32| {
        let low = plant.cells.iter().map(axis).min()?;
        Some((low, plant.cells.iter().map(axis).max()?))
    };
    let ((x0, x1), (y0, y1), (z0, z1)) = (span(|p| p.x)?, span(|p| p.y)?, span(|p| p.z)?);
    let (x, z) = ((x0 + x1) / 2, (z0 + z1) / 2);
    let wet = |y: &i32| {
        world
            .block(BlockPos::new(x, *y, z))
            .is_some_and(|b| b != AIR)
    };
    let above = y0 + GRID_TOP + 1;
    let y = (above..=y1).take_while(wet).last().unwrap_or(above);
    Some(Spectacle {
        kind: SpectacleKind::PoolGlow,
        at: BlockPos::new(x, y, z),
        radius: POOL_RADIUS,
        permille: level(plant.device.steam_ml_s(), FULL_STEAM_ML_S),
    })
}

/// 一台机组全部发电口的额定功率。
fn rated(plant: &Plant) -> u64 {
    plant.outlets.iter().map(Outlet::rating).sum()
}

fn rotor(at: BlockPos, plant: &Plant) -> Spectacle {
    Spectacle {
        kind: SpectacleKind::Rotor { turn: plant.turn },
        at,
        radius: 0,
        permille: level(plant.meter.rate(), rated(plant)),
    }
}

fn bridge(at: BlockPos, plant: &Plant) -> Spectacle {
    Spectacle {
        kind: SpectacleKind::RefuelBridge { turn: plant.turn },
        at,
        radius: 0,
        permille: if plant.device.refuelling() { 1000 } else { 0 },
    }
}

fn plume(mouth: &[BlockPos], rows: &BTreeMap<BlockPos, Plant>) -> Spectacle {
    let n = mouth.len().max(1) as i64;
    let mean = |axis: fn(&BlockPos) -> i32| {
        let sum: i64 = mouth.iter().map(|p| i64::from(axis(p))).sum();
        sum.div_euclid(n) as i32
    };
    let at = BlockPos::new(mean(|p| p.x), mean(|p| p.y), mean(|p| p.z));
    let (mut made, mut cap) = (0, 0);
    for (&pos, plant) in rows {
        if matches!(plant.kind, Kind::Turbine | Kind::GrandTurbine) && near(pos, at) {
            made += plant.meter.rate();
            cap += rated(plant);
        }
    }
    // 汽口可以是镂空的格栅，所以按占地的宽度算，不按格数。
    let wide = |axis: fn(&BlockPos) -> i32| {
        let (low, high) = (mouth.iter().map(axis).min(), mouth.iter().map(axis).max());
        low.zip(high).map_or(0, |(a, b)| b.abs_diff(a)) + 1
    };
    let radius = wide(|p| p.x).max(wide(|p| p.z)).div_ceil(2);
    Spectacle {
        kind: SpectacleKind::Plume,
        at,
        radius: u8::try_from(radius).unwrap_or(u8::MAX),
        permille: level(made, cap),
    }
}

#[cfg(test)]
mod tests {
    use super::level;

    #[test]
    fn strength_moves_in_steps_of_five_percent() {
        assert_eq!(level(0, 100), 0);
        assert_eq!(level(1, 1_000), 50);
        assert_eq!(level(52, 100), 500);
        assert_eq!(level(53, 100), 550);
        assert_eq!(level(14_400, 14_580), 1000);
        assert_eq!(level(9, 0), 0);
        assert_eq!(level(300, 200), 1000);
    }
}
