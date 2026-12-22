//! 生物位置的只读出口，网页监控画面用。

use super::Wildlife;
use mw_mod_actors::ActorsRead;

impl Wildlife {
    /// 活跃生物脚下的世界坐标（米）。
    pub(in crate::authority) fn active_feet(&self) -> impl Iterator<Item = [f32; 3]> + '_ {
        self.actors
            .book()
            .active()
            .map(|a| a.pose.pos_mm.map(|v| v as f32 / 1000.0))
    }
}
