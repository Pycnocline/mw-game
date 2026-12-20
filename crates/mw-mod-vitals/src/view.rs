//! 只读视图特征，`Domain::View` 即 `dyn VitalsRead`。

use crate::{VitalsRec, VitalsState};
use mw_vitals::VitalsConfig;

/// 体征域的只读视图。服务端由快照适配，单机由借用字段适配。
pub trait VitalsRead {
    /// 全世界共用的体征配置。
    fn config(&self) -> &VitalsConfig;
    /// 玩家当前体征，不在场为 `None`。
    fn rec(&self, player: u64) -> Option<&VitalsRec>;
    /// 玩家修订，不在场为 0。
    fn rev(&self, player: u64) -> u64;
}

impl VitalsRead for VitalsState {
    fn config(&self) -> &VitalsConfig {
        VitalsState::config(self)
    }

    fn rec(&self, player: u64) -> Option<&VitalsRec> {
        VitalsState::rec(self, player)
    }

    fn rev(&self, player: u64) -> u64 {
        VitalsState::rev(self, player)
    }
}
