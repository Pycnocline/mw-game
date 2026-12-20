//! 联机重生的决策：服务端通知死亡后本机进入死亡状态（画面与输入同单机），玩家按重生键才发 `Respawn`，
//! 服务端确认后收起死亡画面，位置由随后的入场位置给出；被拒则允许再按。
//!
//! 本机不复原体征：生命与饱腹以服务端为准，这里只记“是否死着”和“是否已发出请求”。

use super::RemoteCmd;
use crate::VoxelGame;

/// 死亡与重生请求的进度。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Death {
    /// 活着。
    #[default]
    Alive,
    /// 死着，还没请求重生。
    Dead,
    /// 已发出重生请求，等服务端回执。
    Asked,
}

impl VoxelGame {
    /// 联机局里本机是否处于死亡状态（服务端通知过死亡，还没确认重生）。单机恒为否。
    pub(crate) fn remote_dead(&self) -> bool {
        self.remote_edits
            .as_ref()
            .is_some_and(|e| e.sync.death != Death::Alive)
    }

    /// 服务端通知死亡。
    pub(super) fn mark_remote_dead(&mut self) {
        if let Some(edits) = self.remote_edits.as_mut() {
            edits.sync.death = Death::Dead;
        }
    }

    /// 死着时按下重生键：第一次排一条 `Respawn`，等回执期间不重复。返回是否死着（按键是否用掉）。
    pub fn request_remote_respawn(&mut self) -> bool {
        let Some(edits) = self.remote_edits.as_mut() else {
            return false;
        };
        match edits.sync.death {
            Death::Alive => return false,
            Death::Dead => {
                edits.sync.death = Death::Asked;
                edits.sync.uses.push(RemoteCmd::Respawn);
            }
            Death::Asked => {}
        }
        true
    }

    /// 服务端确认重生：活过来，死亡画面收起。
    pub fn remote_respawned(&mut self) {
        if let Some(edits) = self.remote_edits.as_mut() {
            edits.sync.death = Death::Alive;
        }
    }

    /// 重生请求被拒或结果未知：仍算死着，可以再按一次。
    /// 玩家其实已是活的（例如重连后收到旧通知）时，服务端会一直拒绝，所以只放行重试、不伪装成活着。
    pub fn remote_respawn_refused(&mut self) {
        if let Some(edits) = self.remote_edits.as_mut() {
            if edits.sync.death == Death::Asked {
                edits.sync.death = Death::Dead;
            }
        }
    }
}
