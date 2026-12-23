//! 服务端工厂镜像里的巨构停靠点。

use super::FactoryHost;

impl FactoryHost {
    pub(in crate::authority) fn dock_spots(&self) -> Vec<mw_factory_host::DockSpot> {
        self.state.dock_spots()
    }
}
