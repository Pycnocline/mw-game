//! 手里拿着压板线的一件、对准已放好的一件时，新的那件自动接到线的空头上，前沿对齐、朝向一致。
//!
//! 只在单机用；联机时照普通整机放，由玩家自己对齐。

use crate::game::VoxelGame;
use crate::survival::{Hand, Mode, Survival};
use mw_machine::press_line::Parts;
use mw_player::{Hit, UseAction};
use mw_world::body::cells_of;
use mw_world::{BlockAccess, BlockId, BlockPos, BlockRegistry};

impl VoxelGame {
    /// 这次右键该接在哪：新一件的主格和转好向的方块。
    fn line_joint(
        &self,
        target: Option<Hit>,
        held: Option<BlockId>,
    ) -> Option<(BlockPos, BlockId)> {
        let (hit, held) = (target?, held?);
        let parts = Parts::new(&*self.registry);
        let (part, _) = parts.of(held)?;
        let world = self.dim.streamer.world();
        let aim = self.machine_home(BlockPos::new(hit.cell.x, hit.cell.y, hit.cell.z));
        let (_, turn) = parts.of(world.block(aim)?)?;
        let block = parts.block(part, turn)?;
        Some((parts.joins_at(world, aim, block)?, block))
    }

    /// 能接就接上，返回放下的主格；不是这种情况返回 `None`。接上或放不下时这次右键都用掉。
    pub(crate) fn join_line(
        &mut self,
        action: &mut Option<UseAction>,
        target: Option<Hit>,
        (held, hand): (Option<BlockId>, Hand),
        survival: Option<&mut Survival<'_>>,
        notices: &mut Vec<String>,
    ) -> Option<BlockPos> {
        action.as_ref()?;
        let (at, block) = self.line_joint(target, held)?;
        *action = None;
        let creative = survival.as_deref().is_none_or(|s| s.mode == Mode::Creative);
        if let Some(why) = (!creative).then(|| self.place_blocked(block)).flatten() {
            notices.push(why.to_owned());
            return None;
        }
        let body = self.player.body.aabb(&self.player.cfg);
        let world = self.dim.streamer.world();
        let clear = |p: BlockPos| {
            let empty = world
                .block(p)
                .is_some_and(|b| !self.registry.is_solid(b) && !self.registry.is_liquid(b));
            empty && !body.overlaps_cell(glam::IVec3::new(p.x, p.y, p.z))
        };
        if !std::iter::once(at)
            .chain(cells_of(&*self.registry, at, block))
            .all(clear)
        {
            notices.push(mw_mod_terrain::NO_ROOM.to_owned());
            return None;
        }
        self.set_block(at, block)?;
        self.dim.streamer.mark_interactive(at);
        if let Some(s) = survival {
            s.consume_from(hand);
        }
        Some(at)
    }
}
