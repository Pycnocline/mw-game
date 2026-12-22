//! 员工岗位：每间厂房三个空位，填上才有加成，空着照样满速运转。
//!
//! 这里只认“这个岗位有没有人”，不管人从哪来、住在哪；招人的模块用 [`PlantSite::set_crew`] 填。
//! 加成只看游戏时间里的岗位状态，随厂房存档。

use mw_world::BlockPos;

use crate::site::PlantSite;

/// 工程师让设备每刻多推进多少毫秒：五十毫秒多走十毫秒，即快两成（暂定）。
const ENGINEER_MS: u64 = 10;
/// 质检员让分级产品按高出这么多点的洁净度定级（暂定）；开工线不变。
const INSPECTOR_POINTS: u8 = 5;
/// 有调度员时搬运车的速度倍数（暂定）。
const DISPATCHER_SPEED: u64 = 2;

/// 一间厂房的岗位，默认全空。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Crew {
    /// 工程师：设备加工快两成，每批用电也跟着少。
    pub engineer: bool,
    /// 质检员：按洁净度定产量的设备良品更多。
    pub inspector: bool,
    /// 调度员：搬运车跑得更快。
    pub dispatcher: bool,
}

impl Crew {
    pub(crate) fn extra_ms(self) -> u64 {
        if self.engineer {
            ENGINEER_MS
        } else {
            0
        }
    }

    pub(crate) fn graded_at(self, percent: u8) -> u8 {
        let bonus = if self.inspector { INSPECTOR_POINTS } else { 0 };
        percent.saturating_add(bonus).min(100)
    }

    pub(crate) fn cart_speed(self) -> u64 {
        if self.dispatcher {
            DISPATCHER_SPEED
        } else {
            1
        }
    }

    pub(crate) fn to_byte(self) -> u8 {
        let bits = [self.engineer, self.inspector, self.dispatcher];
        bits.iter().rev().fold(0, |b, &on| (b << 1) | u8::from(on))
    }

    pub(crate) fn from_byte(b: u8) -> Option<Self> {
        (b < 8).then_some(Self {
            engineer: b & 1 != 0,
            inspector: b & 2 != 0,
            dispatcher: b & 4 != 0,
        })
    }
}

impl PlantSite {
    /// 填或撤某间厂房的岗位；没有这个终端时返回 `false`。已经上路的车不改速度。
    pub fn set_crew(&mut self, terminal: BlockPos, crew: Crew) -> bool {
        let hall = self.halls.get_mut(&terminal);
        hall.map(|h| h.crew = crew).is_some()
    }

    /// 某间厂房现在的岗位。
    pub fn crew(&self, terminal: BlockPos) -> Option<Crew> {
        self.halls.get(&terminal).map(|h| h.crew)
    }
}
