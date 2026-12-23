//! 联机拿谐导棒或棒头右键：点充谐台是充谐或装棒头，拿修补棒头的棒点别的方块是修补。交服务端结算。

use super::RemoteCmd;
use crate::game::VoxelGame;
use crate::survival::Survival;
use mw_player::Hit;
use mw_sandbox::wand::{is_wand_item, wand, Focus};
use mw_world::{BlockPos, BlockRegistry};

impl VoxelGame {
    /// 返回这次右键是否已经作为手持谐导棒的用法发给服务端。
    pub(crate) fn pick_remote_wand(
        &mut self,
        pressed: bool,
        target: Option<Hit>,
        survival: Option<&Survival<'_>>,
    ) -> bool {
        let (Some(hit), Some(s), true) = (target, survival, pressed) else {
            return false;
        };
        let Some(held) = s.inv.held() else {
            return false;
        };
        if !is_wand_item(&s.items.get(held.item).key) {
            return false;
        }
        let pos = BlockPos::new(hit.cell.x, hit.cell.y, hit.cell.z);
        let Some(def) = self.block(pos).and_then(|id| self.registry.def(id)) else {
            return false;
        };
        let charger = def.name == "base:essence_charger";
        // 修补只在点普通方块时用，箱子、机器照常打开。
        let mends = wand(s.items, held).is_some_and(|(_, w)| w.focus == Some(Focus::Mend))
            && !self
                .block(pos)
                .is_some_and(|id| self.registry.is_usable(id));
        if !charger && !mends {
            return false;
        }
        self.push_remote_use(RemoteCmd::ToolUse {
            pos: [pos.x, pos.y, pos.z],
        });
        true
    }
}
