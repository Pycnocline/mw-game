//! 联机手持桶右键：只判断玩家指着什么，舀和倒由服务端按 `mw_sandbox::bucket` 裁决。

use super::RemoteCmd;
use crate::bucket_use::first_fluid;
use crate::game::VoxelGame;
use crate::game_edit::face_of;
use crate::survival::Survival;
use mw_player::{FrameInput, FrameOutput};
use mw_sandbox::bucket::{poured_block, EMPTY_BUCKET};

impl VoxelGame {
    /// 本帧右键且手持桶时发一条舀放命令。返回这次右键是否已有去处。
    pub(crate) fn pick_remote_bucket(
        &mut self,
        input: &FrameInput,
        out: &FrameOutput,
        survival: Option<&Survival<'_>>,
    ) -> bool {
        let Some(s) = survival.filter(|_| input.use_pressed) else {
            return false;
        };
        let Some(held) = s.inv.held() else {
            return false;
        };
        let key = s.items.get(held.item).key.as_str();
        let cmd = if key == EMPTY_BUCKET {
            let eye = out.camera.eye.to_array();
            let dir = self.player().look.direction().to_array();
            let Some((pos, true)) = first_fluid(self, eye, dir) else {
                return false;
            };
            RemoteCmd::Bucket {
                pos: [pos.x, pos.y, pos.z],
                face: 2,
            }
        } else {
            let hit = out.target.filter(|_| poured_block(key).is_some());
            let Some((hit, face)) = hit.and_then(|h| Some((h, face_of(h.normal)?))) else {
                return false;
            };
            RemoteCmd::Bucket {
                pos: hit.cell.to_array(),
                face,
            }
        };
        self.push_remote_use(cmd);
        true
    }
}
