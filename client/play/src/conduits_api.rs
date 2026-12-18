//! 游戏会话对外的管线标签入口：界面选择器和渲染器从这里读写标签。

use crate::conduits::{Conduits, LabelerAction};
use crate::game::VoxelGame;
use mw_logistics::tag_look::{LookError, TagLook};
use mw_machine::Dropped;
use mw_world::{BlockPos, WorldEvent};

impl VoxelGame {
    /// 管线标签、标签外观与手持打标器。界面选择器和渲染器借它读写标签。
    /// 打标需要同时读世界，用 [`VoxelGame::label`]。
    pub fn conduits(&self) -> &Conduits {
        &self.conduits
    }

    /// 手持打标器：按选择器给出的外观与标签，对世界里的管线打标。
    pub fn label(
        &mut self,
        tag: u16,
        look: TagLook,
        action: &LabelerAction,
    ) -> Result<usize, LookError> {
        self.conduits
            .apply_choice(self.streamer.world(), tag, look, action)
    }

    /// 右键吸取光标下管线的标签。
    pub fn pick_tag(&self, p: BlockPos) -> Option<u16> {
        self.conduits.pick(self.streamer.world(), p)
    }

    /// 本帧的世界事件：保险库、机器、管线、箱子按顺序处理，返回要还给玩家的物品。
    pub(crate) fn apply_world_events(&mut self, events: &[WorldEvent]) -> Vec<Dropped> {
        let world = self.streamer.world();
        self.vault.apply(world, events);
        // 先让拆掉的箱子掉出东西，管线重建时才不会再接到它。
        let mut drops = self.containers.on_events(world, events);
        drops.extend(self.industry.apply_with_pipes(
            world,
            &mut self.conduits,
            &mut self.containers,
            events,
        ));
        drops
    }
}
