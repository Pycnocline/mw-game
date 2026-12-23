//! 联机农活：手持锄头、种子、树苗右键，或点成熟作物。按住扫过的格接着做，潜行一次做 3×3。
//!
//! 本机只挑“看着能做”的格发使用命令，能不能做、掉什么都由服务端裁决。

use super::RemoteCmd;
use crate::survival::Survival;
use crate::VoxelGame;
use mw_player::{FrameInput, FrameOutput, UseAction};
use mw_world::{BlockPos, BlockRegistry};

impl VoxelGame {
    /// 本帧右键（或按住扫到新的一格）是不是农活。做了返回 `true`，并拿掉本帧的放置。
    pub(crate) fn pick_remote_farm(
        &mut self,
        input: &FrameInput,
        out: &mut FrameOutput,
        survival: Option<&Survival<'_>>,
    ) -> bool {
        let Some(hit) = out.target.filter(|_| input.use_pressed || input.use_held) else {
            return false;
        };
        let pos = BlockPos::new(hit.cell.x, hit.cell.y, hit.cell.z);
        let swept = !input.use_pressed;
        // 按住放方块时不插手；同一格按住不重复做。
        if swept && (self.swept == Some(pos) || matches!(out.action, Some(UseAction::Place(_)))) {
            return false;
        }
        let held = survival.and_then(|s| Some(s.items.get(s.inv.held()?.item).key.clone()));
        let reach = i32::from(input.movement.sneak);
        let mut done = false;
        for dx in -reach..=reach {
            for dz in -reach..=reach {
                let cell = pos.offset([dx, 0, dz]);
                let works = self
                    .block(cell)
                    .and_then(|b| self.registry.def(b))
                    .is_some_and(|d| {
                        mw_mod_farm::host::use_kind(&d.name, held.as_deref()).is_some()
                            || (mw_mod_farm::host::crop_stage_of(&d.name).is_some()
                                && held.as_deref().is_some_and(mw_sandbox::wand::is_wand_item))
                    });
                if !works {
                    continue;
                }
                let at = [cell.x, cell.y, cell.z];
                self.push_remote_use(match !swept && cell == pos {
                    true => RemoteCmd::ToolUse { pos: at },
                    false => RemoteCmd::FarmSweep { pos: at },
                });
                done = true;
            }
        }
        if done {
            self.swept = Some(pos);
            out.action = None;
        }
        done
    }
}
