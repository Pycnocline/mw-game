//! 游戏会话对外的管线标签入口：界面选择器和渲染器从这里读写标签。

use crate::conduits::{Conduits, LabelerAction};
use crate::game::VoxelGame;
use mw_logistics::tag_look::{LookError, TagLook};
use mw_world::{BlockPos, WorldEvent};
use std::borrow::Cow;

impl VoxelGame {
    /// 天然区块不含设备。重力和地形流体仍接收完整的区块事件。
    pub(crate) fn device_events<'a>(&self, events: &'a [WorldEvent]) -> Cow<'a, [WorldEvent]> {
        let terrain = |e: &WorldEvent| {
            matches!(e, WorldEvent::ChunkLoaded(c)
            if self.streamer.world().chunk(*c).is_some_and(|ch| ch.palette().iter().all(|b| b.0 < self.terrain_end)))
        };
        if events.iter().any(terrain) {
            Cow::Owned(events.iter().filter(|e| !terrain(e)).copied().collect())
        } else {
            Cow::Borrowed(events)
        }
    }

    /// 管线标签、标签外观与手持打标器。界面选择器和渲染器借它读写标签。
    /// 打标需要同时读世界，用 [`VoxelGame::label`]。
    pub fn conduits(&self) -> &Conduits {
        &self.simulation.state().conduits
    }

    /// 手持打标器：按选择器给出的外观与标签，对世界里的管线打标。
    /// 物流模块停用时返回 `Ok(0)`。
    pub fn label(
        &mut self,
        tag: u16,
        look: TagLook,
        action: &LabelerAction,
    ) -> Result<usize, LookError> {
        let Some(p) = self.simulation.edit(mw_mod_logistics::LOGISTICS_ID) else {
            return Ok(0);
        };
        p.conduits
            .apply_choice(self.streamer.world(), tag, look, action)
    }

    /// 右键吸取光标下管线的标签。
    pub fn pick_tag(&self, p: BlockPos) -> Option<u16> {
        self.simulation
            .state()
            .conduits
            .pick(self.streamer.world(), p)
    }

    /// 让这一格管线朝相邻的 `toward` 流；之后整条线按箭头方向搬运。
    /// 物流模块停用时返回 `false`。
    pub fn set_arrow(&mut self, cell: BlockPos, toward: BlockPos) -> bool {
        let Some(p) = self.simulation.edit(mw_mod_logistics::LOGISTICS_ID) else {
            return false;
        };
        p.conduits.set_arrow(self.streamer.world(), cell, toward)
    }

    /// 取下这一格的箭头。物流模块停用时返回 `false`。
    pub fn clear_arrow(&mut self, cell: BlockPos) -> bool {
        let Some(p) = self.simulation.edit(mw_mod_logistics::LOGISTICS_ID) else {
            return false;
        };
        p.conduits.clear_arrow(cell)
    }
}
