//! 门、活板、栅栏门、推拉门、卷帘与布帘的右键开合：薄适配，规则在 `mw-mod-blocks`。
//!
//! 本机只传入钥匙（创造模式视为有）与门洞内的玩家身体，开合结果直接写本机世界并重画网格。
//! 联机时这类方块仍由服务端裁决，本机暂不预测。

mod archive;
pub(crate) mod ruins;

use crate::game::VoxelGame;
use crate::survival::{Mode, Survival};
use glam::IVec3;
use mw_mod_blocks::{toggle, Outcome, UseCtx};
use mw_world::BlockPos;

impl VoxelGame {
    /// 玩家右键点了 `at`：是可开合方块则开合并返回真，附带受阻或缺钥匙的提示键。
    pub(crate) fn use_openable(
        &mut self,
        at: BlockPos,
        survival: Option<&Survival<'_>>,
        notes: &mut Vec<String>,
    ) -> bool {
        // 遗迹宝箱先换成普通箱子，本次右键接着按箱子处理。
        self.unseal_ruin_chest(at);
        let has_key = survival.is_none_or(|s| s.mode == Mode::Creative);
        let body = self.player.body.aabb(&self.player.cfg);
        let inside = usize::from(body.overlaps_cell(IVec3::new(at.x, at.y, at.z)));
        let ctx = UseCtx {
            has_key,
            signal: false,
            inside,
        };
        let reg = self.registry.clone();
        let out = toggle(self.dim.streamer.world_mut(), &*reg, at, ctx);
        match out {
            Outcome::NotOpenable => return false,
            Outcome::NeedKey => notes.push(crate::i18n::tr("play.openable.need_key")),
            Outcome::Blocked => notes.push(crate::i18n::tr("play.openable.blocked")),
            Outcome::Opened | Outcome::Closed => self.dim.streamer.mark_interactive(at),
        }
        true
    }
}
