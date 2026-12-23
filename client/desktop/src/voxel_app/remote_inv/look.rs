//! 准星指着箱子时向服务端要内容，只装进本机副本给信息卡用，不开窗。

use mw_net::NetSession;
use mw_play::{LockWindow, VoxelGame};
use mw_world::BlockPos;

/// 同一只箱子隔多久问一次，秒。
const POLL_SECS: f32 = 1.0;

/// 准星查询的节拍。
#[derive(Default)]
pub(super) struct LookSync {
    wait: f32,
    asked: Option<BlockPos>,
}

impl super::RemoteInv {
    /// 每帧调用。`idle` 表示没有开着或等着开的容器窗口。
    pub(super) fn look(&mut self, session: &NetSession, game: &mut VoxelGame, idle: bool, dt: f32) {
        let look = &mut self.look;
        look.wait -= dt;
        let Some(pos) = game.take_looked_chest() else {
            return;
        };
        if idle && self.awaiting_chest.is_none() && (look.wait <= 0.0 || look.asked != Some(pos)) {
            look.wait = POLL_SECS;
            look.asked = Some(pos);
            session.query_chest([pos.x, pos.y, pos.z]);
        }
    }

    /// 这份回复是不是只为准星问的；是的话在这里装好或丢掉。
    pub(crate) fn looked_arrived(
        &mut self,
        game: &mut VoxelGame,
        pos: BlockPos,
        open: Option<BlockPos>,
        data: Option<&[u8]>,
    ) -> bool {
        if self.look.asked != Some(pos) || self.awaiting_chest == Some(pos) || open == Some(pos) {
            return false;
        }
        // 上锁看不了或箱子没了：信息卡上不显示就是了。
        if let Some(Ok((_, data))) = data.map(LockWindow::window) {
            let _ = game.install_remote_chest(pos, data);
        }
        true
    }
}
