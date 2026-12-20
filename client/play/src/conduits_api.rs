//! 游戏会话对外的事件筛选与管线标签入口。

use crate::game::VoxelGame;
use mw_world::WorldEvent;
use std::borrow::Cow;

#[cfg(feature = "factory")]
use crate::conduits::{Conduits, LabelerAction};
#[cfg(feature = "factory")]
use mw_logistics::tag_look::{LookError, TagLook};
#[cfg(feature = "factory")]
use mw_world::BlockPos;

impl VoxelGame {
    /// 天然区块不含设备。重力和地形流体仍接收完整的区块事件。
    pub(crate) fn device_events<'a>(&self, events: &'a [WorldEvent]) -> Cow<'a, [WorldEvent]> {
        let terrain = |e: &WorldEvent| {
            matches!(e, WorldEvent::ChunkLoaded(c)
            if self.dim.streamer.world().chunk(*c).is_some_and(|ch| ch.palette().iter().all(|b| b.0 < self.terrain_end)))
        };
        if events.iter().any(terrain) {
            Cow::Owned(events.iter().filter(|e| !terrain(e)).copied().collect())
        } else {
            Cow::Borrowed(events)
        }
    }

    /// 管线标签、标签外观与手持打标器。工厂未启用时返回 `None`。
    #[cfg(feature = "factory")]
    pub fn conduits(&self) -> Option<&Conduits> {
        Some(&self.dim.simulation.state().factory.as_ref()?.conduits)
    }

    /// 手持打标器：按选择器给出的外观与标签，对世界里的管线打标。工厂未启用时返回 `None`。
    #[cfg(feature = "factory")]
    pub fn label(
        &mut self,
        tag: u16,
        look: TagLook,
        action: &LabelerAction,
    ) -> Option<Result<usize, LookError>> {
        let factory = self
            .dim
            .simulation
            .edit(mw_mod_logistics::LOGISTICS_ID)?
            .factory
            .as_mut()?;
        Some(
            factory
                .conduits
                .apply_choice(self.dim.streamer.world(), tag, look, action),
        )
    }

    /// 右键吸取光标下管线的标签。
    #[cfg(feature = "factory")]
    pub fn pick_tag(&self, p: BlockPos) -> Option<u16> {
        self.dim
            .simulation
            .state()
            .factory
            .as_ref()?
            .conduits
            .pick(self.dim.streamer.world(), p)
    }

    /// 让这一格管线朝相邻的 `toward` 流；之后整条线按箭头方向搬运。
    #[cfg(feature = "factory")]
    pub fn set_arrow(&mut self, cell: BlockPos, toward: BlockPos) -> bool {
        let Some(state) = self.dim.simulation.edit(mw_mod_logistics::LOGISTICS_ID) else {
            return false;
        };
        let Some(factory) = state.factory.as_mut() else {
            return false;
        };
        factory
            .conduits
            .set_arrow(self.dim.streamer.world(), cell, toward)
    }

    /// 取下这一格的箭头。
    #[cfg(feature = "factory")]
    pub fn clear_arrow(&mut self, cell: BlockPos) -> bool {
        let Some(state) = self.dim.simulation.edit(mw_mod_logistics::LOGISTICS_ID) else {
            return false;
        };
        let Some(factory) = state.factory.as_mut() else {
            return false;
        };
        factory.conduits.clear_arrow(cell)
    }
}
