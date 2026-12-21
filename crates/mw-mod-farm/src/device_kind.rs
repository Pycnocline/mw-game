//! 被动农区机器的种类：方块名、周期、要查看的周围格子。
use crate::devices::{DEVICE_BLOCKS, MAPLE, WATER};
use mw_crops::bio_cls_machine_later::{
    FISH_POND_T1, FISH_POND_T3, FISH_TRAP, NURSERY, POND_T1_SIDE, POND_T3_SIDE, SAP_TAP,
};

/// 暂定：下雨时每 30 秒进 1/4 份水。
pub(super) const RAIN_QUARTER_MS: u64 = 30_000;
const SIDES: [[i32; 3]; 4] = [[1, 0, 0], [-1, 0, 0], [0, 0, 1], [0, 0, -1]];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Kind {
    Pond,
    LargePond,
    Trap,
    SapTap,
    Nursery,
    RainCatcher,
}

impl Kind {
    pub(super) const ALL: [Kind; 6] = [
        Kind::Pond,
        Kind::LargePond,
        Kind::Trap,
        Kind::SapTap,
        Kind::Nursery,
        Kind::RainCatcher,
    ];
    pub(super) fn name(self) -> &'static str {
        DEVICE_BLOCKS[self as usize].1
    }
    pub(super) fn period_ms(self) -> u64 {
        match self {
            Kind::Pond => FISH_POND_T1.period_ms,
            Kind::LargePond => FISH_POND_T3.period_ms,
            Kind::Trap => FISH_TRAP.period_ms,
            Kind::SapTap => SAP_TAP.period_ms,
            Kind::Nursery => NURSERY.period_ms,
            Kind::RainCatcher => RAIN_QUARTER_MS,
        }
    }
    /// 需要查看的相对位置；苗圃不看周围。
    pub(super) fn offsets(self) -> Vec<[i32; 3]> {
        let square = |side: u32| {
            let r = side as i32 / 2;
            (-r..=r)
                .flat_map(|x| (-r..=r).map(move |z| [x, -1, z]))
                .collect()
        };
        match self {
            Kind::Pond => square(POND_T1_SIDE),
            Kind::LargePond => square(POND_T3_SIDE),
            Kind::Trap => SIDES.into_iter().chain([[0, -1, 0]]).collect(),
            Kind::SapTap => SIDES.to_vec(),
            Kind::Nursery | Kind::RainCatcher => Vec::new(),
        }
    }
    pub(super) fn suits(self, names: &[String]) -> bool {
        match self {
            Kind::Pond | Kind::LargePond => names.iter().all(|n| n == WATER),
            Kind::Trap => names.iter().any(|n| n == WATER),
            Kind::SapTap => names.iter().any(|n| n == MAPLE),
            Kind::Nursery | Kind::RainCatcher => true,
        }
    }
}
