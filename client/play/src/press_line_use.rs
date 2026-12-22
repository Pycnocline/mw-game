//! 手里拿着压板线的一件、对准已放好的一件时，新的那件自动接到线的空头上，前沿对齐、朝向一致。
//!
//! 单机和联机同一条规则（[`mw_machine::press_line::joint`]）。

use crate::game::VoxelGame;
use crate::game_edit::face_of;
use crate::remote::RemoteClick;
use crate::survival::{Hand, Mode, Survival};
use mw_machine::press_line::joint;
use mw_player::{Hit, UseAction};
use mw_world::body::cells_of;
use mw_world::{BlockAccess, BlockId, BlockPos, BlockRegistry, LOOK_NONE};

impl VoxelGame {
    /// 这次右键该接在哪：新一件的主格和转好向的方块。
    fn line_joint(
        &self,
        target: Option<Hit>,
        held: Option<BlockId>,
    ) -> Option<(BlockPos, BlockId)> {
        let cell = target?.cell;
        let clicked = BlockPos::new(cell.x, cell.y, cell.z);
        joint(self.dim.streamer.world(), &*self.registry, clicked, held?)
    }

    /// 新一件的每一格是不是都空着，也没压着玩家。
    fn joint_clear(&self, at: BlockPos, block: BlockId) -> bool {
        let body = self.player.body.aabb(&self.player.cfg);
        let world = self.dim.streamer.world();
        let clear = |p: BlockPos| {
            let empty = world
                .block(p)
                .is_some_and(|b| !self.registry.is_solid(b) && !self.registry.is_liquid(b));
            empty && !body.overlaps_cell(glam::IVec3::new(p.x, p.y, p.z))
        };
        std::iter::once(at)
            .chain(cells_of(&*self.registry, at, block))
            .all(clear)
    }

    /// 联机版：本机先显示接好的样子，再报点了哪一格，由服务端按同一规则算出接在哪。
    /// 只认主手。接上或放不下时这次右键都用掉。
    pub(crate) fn join_remote_line(
        &mut self,
        action: &mut Option<UseAction>,
        target: Option<Hit>,
        held: Option<BlockId>,
        notices: &mut Vec<String>,
    ) -> Option<BlockPos> {
        action.as_ref()?;
        let (at, block) = self.line_joint(target, held)?;
        let hit = target?;
        let face = face_of(hit.normal)?;
        *action = None;
        if !self.joint_clear(at, block) {
            notices.push(mw_mod_terrain::NO_ROOM.to_owned());
            return None;
        }
        let click = RemoteClick {
            pos: hit.cell.to_array(),
            face,
            look: LOOK_NONE,
        };
        self.predict_remote_place(at, block, Some(click))
            .then_some(at)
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
        if !self.joint_clear(at, block) {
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
