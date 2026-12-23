//! 服务端工厂镜像里要下发给客户端的停靠点和管线标签。

use super::FactoryHost;

impl FactoryHost {
    pub(in crate::authority) fn dock_spots(&self) -> Vec<mw_factory_host::DockSpot> {
        self.state.dock_spots()
    }

    /// 只回够得着的那一圈。
    pub(in crate::authority) fn label_marks(
        &self,
        center: [i32; 3],
    ) -> mw_factory_host::LabelMarks {
        self.state.label_marks(center, 8)
    }
}
