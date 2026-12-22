//! 一台机器此刻在转、停着还是故障。画面和联机查询共用这一条规则，不影响生产。

use crate::FactoryState;
use mw_machine::Diagnosis as D;
use mw_power::{TermStatus as T, Wait};
use mw_world::BlockPos;

/// 机器给人看的状态。编号写进联机协议。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum Motion {
    /// 停着等料、等电，或者那里没有机器。
    #[default]
    Idle = 0,
    /// 在生产或发电。
    Run = 1,
    /// 产物堵住、等级不够或电压不对。
    Fault = 2,
}

impl Motion {
    /// 从协议编号读回，不认识的编号为 `None`。
    pub fn from_code(code: u8) -> Option<Self> {
        [Self::Idle, Self::Run, Self::Fault]
            .into_iter()
            .find(|m| *m as u8 == code)
    }
}

impl FactoryState {
    /// `pos` 这台机器、发电机或厂内设备的状态。
    pub fn motion(&self, pos: BlockPos) -> Motion {
        // 归厂房统一推进的设备只看厂房；它自己的机器状态那时一直是缺料。
        if self.plant_device_running(pos) == Some(true) {
            return Motion::Run;
        }
        match self.industry.shop.diagnose(pos) {
            Some(D::Running) => Motion::Run,
            Some(D::OutputBlocked(_) | D::FluidBlocked(_) | D::TankOccupied(_) | D::TierTooLow) => {
                Motion::Fault
            }
            Some(D::NoPower(Wait::Status(T::Overvoltage | T::TierTooLow | T::TierConflict))) => {
                Motion::Fault
            }
            Some(_) => Motion::Idle,
            None => match self.industry.generator_status(pos) {
                Some(g) if g.output > 0 => Motion::Run,
                // 风吹着叶片就转，不管有没有机器在用它的力。
                Some(_) if self.wind_turns(pos) => Motion::Run,
                _ => Motion::Idle,
            },
        }
    }

    fn wind_turns(&self, pos: BlockPos) -> bool {
        let factory = &self.industry.shop.factory;
        factory.power.is_turning(factory.plant.grid(), pos)
    }
}
