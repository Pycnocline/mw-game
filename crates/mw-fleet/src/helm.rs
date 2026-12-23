//! 驾驶按键的时刻表：客户端说从第几步起换成什么操作，物理走到那一步才换。
//!
//! 两边按同一个步号换操作，客户端先算出来的路就和服务端随后算的一样，不受网络忽快忽慢影响。
use crate::fleet::Fleet;
use mw_motion::Pose;
use mw_space_store::SpaceKey;
use mw_vehicle::Controls;
use std::collections::BTreeMap;

/// 一份上报最多带几次换挡。
pub const MOST_TURNS: usize = 64;
/// 最多提前多少步排好，再远的不收。
const FARTHEST: u64 = 180;

/// 司机报给服务端的按键。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct HelmAsk {
    /// 开的是哪辆。
    pub key: u32,
    /// 到第几步为止的按键都在这里了。
    pub upto: u64,
    /// 从第几步起换成什么，步号从小到大。服务端没确认过的每次都带上，丢一份不要紧。
    pub turns: Vec<(u64, Controls)>,
}

/// 服务端对 [`HelmAsk`] 的回答。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HelmTell {
    /// 开的是哪辆。
    pub key: u32,
    /// 回答的是 `upto` 为几的那份。
    pub upto: u64,
    /// 到第几步为止的按键都收到了。
    pub heard: u64,
    /// 收到时还剩几步才用得上；负数是来晚了，那几步已经照旧的操作走完。
    pub early: i64,
    /// 姿态是走完第几步时的。
    pub step: u64,
    /// 载具的姿态和速度。
    pub pose: Pose,
    /// 电动机分到所需电量的几成；没在出力时没有。
    pub share: Option<f32>,
}

/// 按键在网络上的精度：每项一个字节。客户端自己算之前也要先取整，两边才一样。
#[must_use]
pub fn coarse(c: Controls) -> Controls {
    let f = |v: f32| (v.clamp(-1.0, 1.0) * 127.0).round() / 127.0;
    Controls {
        throttle: f(c.throttle),
        steer: f(c.steer),
        lift: f(c.lift),
        ..c
    }
}

/// 还没轮到的换挡。
pub(crate) type Helm = BTreeMap<u64, Controls>;

impl Fleet {
    /// 物理走完了第几步。
    #[must_use]
    pub fn steps(&self) -> u64 {
        self.done.unwrap_or(0)
    }

    /// 排好以后几步的操作。已经过去的步号在下一步补上，太远的不收。
    pub fn plan(&mut self, key: SpaceKey, turns: impl IntoIterator<Item = (u64, Controls)>) {
        if !self.berths.contains_key(&key) {
            return;
        }
        let last = self.steps() + FARTHEST;
        let helm = self.helms.entry(key).or_default();
        helm.extend(turns.into_iter().filter(|(step, _)| *step <= last));
    }

    /// 走第 `step` 步之前，把轮到的操作交给物理。
    pub(crate) fn turn_helms(&mut self, step: u64) {
        let mut helms = std::mem::take(&mut self.helms);
        helms.retain(|&key, helm| {
            let later = helm.split_off(&(step + 1));
            if let Some((_, controls)) = std::mem::replace(helm, later).pop_last() {
                self.set_levers(key, controls);
            }
            !helm.is_empty() && self.berths.contains_key(&key)
        });
        self.helms = helms;
    }

    /// 电动机分到所需电量的几成；没有电动机或没在出力时没有。
    #[must_use]
    pub fn motor_share(&self, key: SpaceKey) -> Option<f32> {
        let id = self.live(key)?;
        let (motors, effort) = self.physics.motors(id);
        if motors.is_empty() || effort <= 0.0 {
            return None;
        }
        Some((self.physics.current(id) / motors.len() as f32).clamp(0.0, 1.0))
    }
}
