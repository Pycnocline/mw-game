//! 联机机器窗口的转发：右键机器先向服务端查询，窗口里的放入、加燃料、取走发成工厂命令，
//! 命令落定后重新查询，覆盖本机预测。窗口开着时还按固定间隔刷新，进度与状态才会动。

use super::RemoteInv;
use crate::voxel_app::Play;
use crate::voxel_ui::{MachineCmd, VoxelUi};
use mw_net::{NetSession, SessionCmd};
use mw_play::Tell;
use mw_ui::i18n::{tr, tr_args};
use mw_world::BlockPos;

/// 工厂命令种类：使用方块（`mw_mod_factory::Kind::Use` 的线上编码）。
const KIND_USE: u8 = 5;
/// 使用方块命令的物品名。
const USE_ITEM: &str = "use";

/// 窗口开着时的刷新间隔，毫秒。
const REFRESH_MS: f32 = 1000.0;

#[derive(Default)]
pub(super) struct MachineSync {
    /// 已经问过服务端、等着开窗的机器。
    pub(super) awaiting: Option<BlockPos>,
    /// 窗口里发过命令，等命令落定后重新取一次服务端内容。
    pub(super) dirty: bool,
    /// 距上次刷新过去的毫秒。
    since_ms: f32,
    /// 右键的方块服务端说不是机器：改发一次“使用方块”，由服务端判定有没有处理者。
    use_at: Option<BlockPos>,
}

impl RemoteInv {
    /// 服务端窗口内容到了。返回是否要开窗（本机正等着这一台）；窗口里已开着的机器是刷新。
    pub(in crate::voxel_app) fn machine_arrived(&mut self, pos: BlockPos) -> bool {
        if self.machine.awaiting == Some(pos) {
            self.machine.awaiting = None;
            return true;
        }
        false
    }

    /// 右键的不是机器：登记一次使用，下一次转发时发出。
    pub(in crate::voxel_app) fn machine_not_found(&mut self, pos: BlockPos) {
        if pos != mw_play::POUCH {
            self.machine.use_at = Some(pos);
        }
    }

    /// 查询失败：不再等这一台。
    pub(in crate::voxel_app) fn machine_failed(&mut self, pos: BlockPos) {
        if self.machine.awaiting == Some(pos) {
            self.machine.awaiting = None;
        }
    }

    /// 窗口里的机器命令都已落定。
    pub(in crate::voxel_app) fn machine_settled(&self) -> bool {
        self.settled()
    }
}

/// 每帧在背包操作发完之后调用：登记查询、发窗口命令，并在命令落定后安排刷新。
pub(super) fn forward(session: &NetSession, vui: &mut VoxelUi, inv: &mut RemoteInv, dt: f32) {
    if let Some(pos) = vui.take_machine_request() {
        session.query_machine([pos.x, pos.y, pos.z]);
        inv.machine.awaiting = Some(pos);
    }
    if let Some(pos) = vui.take_cover_query() {
        session.query_machine([pos.x, pos.y, pos.z]);
    }
    if let Some(pos) = inv.machine.use_at.take() {
        // 被拒（那里没有可使用的方块）时静默：命令进待落定集合，不提示。
        let cmd = SessionCmd::Factory {
            pos: [pos.x, pos.y, pos.z],
            kind: KIND_USE,
            item: USE_ITEM.to_owned(),
            count: 1,
            expect_rev: 0,
        };
        if let Some(key) = session.send(cmd) {
            inv.pending.insert(key);
            inv.tell.insert(key, Tell::Use);
        }
    }
    let cmds = vui.take_machine_cmds();
    if !cmds.is_empty() {
        inv.machine.dirty = true;
        send_all(session, inv, cmds, Tell::Quiet);
    }
    if !inv.settled() {
        return;
    }
    if let Some(pos) = inv.machine.refresh(vui.open_machine_pos(), dt) {
        session.query_machine([pos.x, pos.y, pos.z]);
    }
}

impl MachineSync {
    fn refresh(&mut self, open: Option<BlockPos>, dt: f32) -> Option<BlockPos> {
        let Some(pos) = open else {
            // 初次查询时窗口尚未打开，只复位刷新计时，不能清掉等候中的目标。
            self.dirty = false;
            self.since_ms = 0.0;
            return None;
        };
        self.since_ms += dt * 1000.0;
        if self.dirty || self.since_ms >= REFRESH_MS {
            self.dirty = false;
            self.since_ms = 0.0;
            return Some(pos);
        }
        None
    }
}

fn send_all(session: &NetSession, inv: &mut RemoteInv, cmds: Vec<MachineCmd>, tell: Tell) {
    // 放入与加燃料取的是背包里的东西；光标上拿着的那堆服务端还算在光标里，先收回背包。
    if cmds.iter().any(MachineCmd::takes_from_bag) {
        if let Some(key) = session.send(SessionCmd::GridClear) {
            inv.pending.insert(key);
        }
    }
    for c in cmds {
        let cmd = SessionCmd::Factory {
            pos: c.pos,
            kind: c.kind,
            item: c.item,
            count: c.count,
            expect_rev: 0,
        };
        if let Some(key) = session.send(cmd) {
            inv.pending.insert(key);
            inv.tell.insert(key, tell);
        }
    }
}

impl Play {
    /// 服务端机器窗口内容到了：本机正等着就开窗，窗口开着同一台且命令都落定了就刷新。
    pub(in crate::voxel_app) fn on_machine_contents(
        &mut self,
        pos: [i32; 3],
        data: Option<Vec<u8>>,
    ) {
        let pos = BlockPos::new(pos[0], pos[1], pos[2]);
        match self.vui.cover_arrived(pos, data.as_deref()) {
            Ok(true) => return,
            Ok(false) => {}
            Err(e) => {
                self.push_notice(tr_args("desk.net.machine_failed", &[("error", &e)]));
                return;
            }
        }
        // 面件设置只给面件窗口用；别的窗口看附在后面的原内容。
        // 储能柜只有信息卡内容，没有窗口。
        let data = data.filter(|d| !mw_play::is_storage_card(d));
        let data = data.and_then(|d| match mw_play::PipeWindow::split_covers(&d) {
            Ok((_, inner)) => (!inner.is_empty()).then(|| inner.to_vec()),
            Err(_) => Some(d),
        });
        let open = self.remote_inv.machine_arrived(pos);
        if self.run_quick(pos, data.as_deref()) {
            return;
        }
        // 还有命令在途时，窗口里的内容比这份旧快照新；落定后会再取一次。
        let refresh = self.vui.open_machine_pos() == Some(pos) && self.remote_inv.machine_settled();
        if !open && !refresh {
            return;
        }
        let Some(data) = data else {
            // 右键的不是机器：不开窗，改试一次通用的“使用方块”；窗口开着的机器没了就关窗。
            if open && self.game.is_aboard(pos) {
                self.push_notice(tr("play.vehicle.idle"));
            } else if open {
                self.remote_inv.machine_not_found(pos);
            }
            if refresh {
                self.vui.close_remote_machine();
                self.push_notice(tr("desk.net.machine_gone"));
            }
            return;
        };
        if let Err(e) = self.vui.adopt_remote_machine(&self.game, pos, &data, open) {
            self.push_notice(tr_args("desk.net.machine_failed", &[("error", &e)]));
        }
    }

    /// 这一格记着快速操作就发命令、给提示，返回 `true`（不再开窗）。
    fn run_quick(&mut self, pos: BlockPos, data: Option<&[u8]>) -> bool {
        let mw_play::QuickReply::Done { cmds, notes } = self.game.remote_quick(pos, data) else {
            return false;
        };
        for note in notes {
            self.push_notice(note);
        }
        let at = [pos.x, pos.y, pos.z];
        if let Some(session) = &self.net {
            let cmds = cmds.into_iter().map(|c| MachineCmd {
                pos: at,
                kind: c.kind,
                item: c.item,
                count: c.count,
            });
            send_all(session, &mut self.remote_inv, cmds.collect(), Tell::Fail);
        }
        true
    }

    /// 机器窗口查询失败。
    pub(in crate::voxel_app) fn on_machine_failed(&mut self, pos: [i32; 3], error: &str) {
        self.game
            .remote_quick_failed(BlockPos::new(pos[0], pos[1], pos[2]));
        self.vui.close_lock_target(pos);
        self.vui.cover_failed(BlockPos::new(pos[0], pos[1], pos[2]));
        self.remote_inv
            .machine_failed(BlockPos::new(pos[0], pos[1], pos[2]));
        self.push_notice(tr_args("desk.net.machine_failed", &[("error", error)]));
    }
}

#[test]
fn frequency_and_machine_queries_survive_frames_before_the_first_reply() {
    let mut inv = RemoteInv::default();
    for pos in [mw_play::POUCH, BlockPos::new(3, 4, 5)] {
        inv.machine.awaiting = Some(pos);
        for _ in 0..3 {
            assert_eq!(inv.machine.refresh(None, 0.016), None);
        }
        assert!(inv.machine_arrived(pos));
        assert!(!inv.machine_arrived(pos));
        assert_eq!(inv.machine.refresh(Some(pos), 0.016), None);
        inv.machine.dirty = true;
        assert_eq!(inv.machine.refresh(Some(pos), 0.016), Some(pos));
        inv.machine_not_found(pos);
        assert_eq!(
            inv.machine.use_at.take(),
            (pos != mw_play::POUCH).then_some(pos)
        );
    }
}
