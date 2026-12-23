//! 联机手持加深件右键抽屉柜：不开窗，交服务端装。

use super::RemoteCmd;
use crate::game::VoxelGame;
use crate::survival::Survival;
use mw_mod_containers::{drawer_spec, DEPTH_KIT_ITEM};
use mw_player::UseAction;
use mw_world::{BlockPos, BlockRegistry};

impl VoxelGame {
    /// 返回这次右键是否已经发给服务端装加深件。
    pub(crate) fn pick_remote_kit(
        &mut self,
        action: Option<UseAction>,
        survival: Option<&Survival<'_>>,
    ) -> bool {
        let Some(UseAction::Use(c)) = action else {
            return false;
        };
        let holding = survival.is_some_and(|s| {
            let held = s.inv.held();
            held.is_some_and(|h| s.items.get(h.item).key == DEPTH_KIT_ITEM)
        });
        let drawer = self
            .block(BlockPos::new(c.x, c.y, c.z))
            .and_then(|id| self.registry.def(id))
            .is_some_and(|d| drawer_spec(&d.name).is_some());
        if !holding || !drawer {
            return false;
        }
        self.push_remote_use(RemoteCmd::ToolUse { pos: c.to_array() });
        true
    }
}
