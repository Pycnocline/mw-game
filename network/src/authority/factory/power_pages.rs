//! 发电设备的页面：部件右键看自己的状态，控制台和信息屏看总览。

use super::FactoryHost;
use mw_world::BlockPos;

impl FactoryHost {
    pub(super) fn power_page(
        &self,
        at: BlockPos,
        allowed: impl Fn([i32; 3]) -> bool,
    ) -> Option<Vec<u8>> {
        if let Some(view) = self.state.part_view(&self.mirror, at) {
            return Some(mw_packs::part_page(&view).encode());
        }
        let view = self.state.station_view(&self.mirror, at, allowed)?;
        Some(mw_packs::station_page(&view).encode())
    }
}
