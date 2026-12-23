//! 厂房和港口给联机玩家看的：终端、设备和调度台的页面，搬运车和货船的位置。页面描述与单机同一份。

use super::FactoryHost;
use mw_factory_host::{CartMark, ShipMark};
use mw_packs::SitePage;
use mw_world::{BlockAccess, BlockPos};

impl FactoryHost {
    /// `at` 处厂房终端、厂内设备或港口调度台的页面，单独放着的设备说该放到哪；都不是为 `None`。
    pub(super) fn plant_page(&self, at: BlockPos) -> Option<SitePage> {
        let state = &self.state;
        if let Some(view) = state.plant_view(at) {
            let short = state.plant_short(&view);
            return Some(mw_packs::plant_page(&view, short, &state.plant_prints(at)));
        }
        if let Some(view) = state.dock_view(at) {
            return Some(mw_packs::dock_page(at, &view, |id| state.item_key(id)));
        }
        let block = self.mirror.block(at);
        let name = block.and_then(|id| self.origin.block_name(id));
        if let Some(hosts) = name.and_then(|n| state.lone_piece(at, n)) {
            return Some(mw_packs::lone_page(&hosts));
        }
        let view = state.plant_piece(at)?;
        Some(mw_packs::piece_page(&view, |res| state.res_key(res)))
    }

    /// `center` 各轴 `radius` 格以内的搬运车。
    pub(in crate::authority) fn cart_marks(&self, center: [i32; 3], radius: i32) -> Vec<CartMark> {
        self.state.cart_marks(center, radius)
    }

    /// `center` 水平 `radius` 格以内的货船。
    pub(in crate::authority) fn ship_marks(&self, center: [i32; 3], radius: i32) -> Vec<ShipMark> {
        self.state.ship_marks(center, radius)
    }
}
