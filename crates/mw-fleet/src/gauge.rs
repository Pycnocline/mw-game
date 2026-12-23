//! 坐着的这辆载具的对接和用电状况，给屏幕提示用。单机直接算，联机由服务端算好发来。

use crate::dock::Docked;
use crate::fleet::{Fleet, State};
use crate::pocket::pocketed;
use mw_space_store::SpaceKey;
use mw_world::BlockPos;

/// 一辆载具此刻的对接和用电状况。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Gauge {
    /// 有收货口对上了，在装货。
    pub loads: bool,
    /// 有发货口对上了，在卸货。
    pub unloads: bool,
    /// 有充电口接通了。
    pub plugged: bool,
    /// 电动机正在出力时，分到所需电量的百分之几；没有电动机或没在出力时没有。
    pub power: Option<u8>,
}

impl Fleet {
    /// `key` 这辆的状况，`docked` 是此刻对上的全部口。
    #[must_use]
    pub fn gauge(&self, key: SpaceKey, docked: &Docked) -> Gauge {
        let aboard = |at: BlockPos| pocketed(at).is_some_and(|(k, _)| k == key);
        Gauge {
            loads: docked.goods.iter().any(|&(_, to)| aboard(to)),
            unloads: docked.goods.iter().any(|&(from, _)| aboard(from)),
            plugged: docked.power.iter().any(|&(a, b)| aboard(a) || aboard(b)),
            power: self.motor_power(key),
        }
    }

    fn motor_power(&self, key: SpaceKey) -> Option<u8> {
        let State::Live(id) = self.berths.get(&key)?.state else {
            return None;
        };
        let (motors, effort) = self.physics.motors(id);
        if motors.is_empty() || effort <= 0.0 {
            return None;
        }
        let share = self.physics.current(id) / motors.len() as f32;
        Some((share.clamp(0.0, 1.0) * 100.0) as u8)
    }
}
