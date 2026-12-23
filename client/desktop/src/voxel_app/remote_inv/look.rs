//! 准星指着箱子、熔炉、机器或储罐时向服务端要内容，只装给信息卡用，不开窗。

use mw_net::NetSession;
use mw_play::{LockWindow, VoxelGame};
use mw_world::BlockPos;

/// 同一格隔多久问一次，秒。
const POLL_SECS: f32 = 1.0;

/// 准星查询的节拍。
#[derive(Default)]
pub(super) struct LookSync {
    wait: f32,
    asked: Option<BlockPos>,
    #[cfg(feature = "factory")]
    machine_wait: f32,
    #[cfg(feature = "factory")]
    machine: Option<BlockPos>,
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
            game.install_looked_box(pos, data);
        }
        true
    }
}

#[cfg(feature = "factory")]
impl super::RemoteInv {
    /// 每帧调用。`idle` 表示没有开着的机器窗口；右键正等着回复时也不问。
    pub(super) fn look_machine(
        &mut self,
        session: &NetSession,
        game: &mut VoxelGame,
        idle: bool,
        dt: f32,
    ) {
        let waiting = self.machine.awaiting.is_some();
        let look = &mut self.look;
        look.machine_wait -= dt;
        let Some(pos) = game.take_looked_machine() else {
            return;
        };
        if idle && !waiting && (look.machine_wait <= 0.0 || look.machine != Some(pos)) {
            look.machine_wait = POLL_SECS;
            look.machine = Some(pos);
            session.query_machine([pos.x, pos.y, pos.z]);
        }
    }

    /// 机器内容到了：是准星问过的那一格就记下。开窗和刷新照常走。
    pub(crate) fn note_looked_machine(
        &self,
        game: &mut VoxelGame,
        pos: [i32; 3],
        data: Option<&[u8]>,
    ) {
        let pos = BlockPos::new(pos[0], pos[1], pos[2]);
        if self.look.machine == Some(pos) {
            game.install_looked_machine(pos, data);
        }
    }

    /// 这次查询失败是不是只有准星在等；是的话不提示。
    pub(crate) fn only_looked(&self, pos: [i32; 3], open: Option<BlockPos>) -> bool {
        let pos = BlockPos::new(pos[0], pos[1], pos[2]);
        self.look.machine == Some(pos) && self.machine.awaiting != Some(pos) && open != Some(pos)
    }
}
