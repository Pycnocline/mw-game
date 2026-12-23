//! 大型发电设备的现状换算成机器窗口的状态与原因码。

use crate::machine_window::WindowState;
use mw_mod_powerplant::{PlantStatus, PowerPlantSite, Stall};
use mw_world::BlockPos;

/// 缺部件时机器窗口里跟着写的内容：部件方块名与该装在哪一格。
pub(crate) fn missing_part(site: &PowerPlantSite, pos: BlockPos) -> Option<String> {
    let (part, at) = site.missing_part(pos)?;
    Some(format!("{}@{} {} {}", part.block(), at.x, at.y, at.z))
}

/// 那里没有成形的发电设备为 `None`。停工原因排在“没有厂房”前面：先让它转起来，再谈限功率。
pub(crate) fn plant_reason(site: &PowerPlantSite, pos: BlockPos) -> Option<(WindowState, u8)> {
    Some(match (site.status(pos)?, site.shelter(pos)) {
        (PlantStatus::Idle(Some(why)), _) => (WindowState::Idle, stall_code(why)),
        (_, Some(false)) => (WindowState::Idle, 7),
        (PlantStatus::Running, _) => (WindowState::Running, 0),
        (PlantStatus::Idle(None), _) => (WindowState::Idle, 22),
    })
}

/// 大型发电设备停着的原因编码，见 `MachineWindow::reason`。
fn stall_code(why: Stall) -> u8 {
    match why {
        Stall::NoFuel => 11,
        Stall::PowerUnused => 12,
        Stall::NoWater => 14,
        Stall::NoSteam => 15,
        Stall::NoRotor => 16,
        Stall::SteamBlocked => 17,
        Stall::CondensateBlocked => 18,
        Stall::OutputBlocked => 19,
        Stall::TurnedOff => 20,
        Stall::NoCoolant => 21,
        Stall::MissingPart(_) => 27,
    }
}
