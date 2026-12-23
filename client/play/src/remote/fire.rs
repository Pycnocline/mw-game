//! 联机拿矿石或泥土右键篝火：不开窗、不睡觉，交服务端染色。

use super::RemoteCmd;
use crate::game::VoxelGame;
use crate::survival::Survival;
use mw_player::UseAction;
use mw_sandbox::campfire::{is_campfire, toss};
use mw_world::{BlockPos, BlockRegistry};

impl VoxelGame {
    /// 返回这次右键是否已经作为撒火发给服务端。
    pub(crate) fn pick_remote_fire(
        &mut self,
        action: Option<UseAction>,
        survival: Option<&Survival<'_>>,
    ) -> bool {
        let Some(UseAction::Use(c)) = action else {
            return false;
        };
        let thrown = survival.is_some_and(|s| {
            let held = s.inv.held();
            held.is_some_and(|h| toss(&s.items.get(h.item).key).is_some())
        });
        let lit = self
            .block(BlockPos::new(c.x, c.y, c.z))
            .and_then(|id| self.registry.def(id))
            .is_some_and(|d| is_campfire(&d.name));
        if !thrown || !lit {
            return false;
        }
        self.push_remote_use(RemoteCmd::ToolUse { pos: c.to_array() });
        true
    }
}
