//! 联机库网终端的转发：右键终端先问服务端，页面上的存取发成库网命令，命令落定后重新问，
//! 页面开着时也按固定间隔刷新。

use super::RemoteInv;
use crate::voxel_app::Play;
use crate::voxel_ui::VoxelUi;
use mw_net::{
    NetSession, RemotePage, SessionCmd, SessionEvent, TerminalView, VaultOp, VAULT_CURSOR,
};
use mw_ui::i18n::{tr, tr_args};
use mw_world::BlockPos;

/// 页面开着时的刷新间隔，毫秒。
const REFRESH_MS: f32 = 1000.0;

#[derive(Default)]
pub(super) struct VaultSync {
    /// 问过服务端、等着开窗的终端。
    awaiting: Option<BlockPos>,
    /// 发过命令，落定后重新问一次。
    dirty: bool,
    since_ms: f32,
}

/// 每帧在背包操作发完之后调用。
pub(super) fn forward(session: &NetSession, vui: &mut VoxelUi, inv: &mut RemoteInv, dt: f32) {
    if let Some(pos) = vui.take_vault_request() {
        session.query_vault([pos.x, pos.y, pos.z], None);
        inv.vault.awaiting = Some(pos);
    }
    let ops = vui.take_vault_ops();
    // 按背包格取东西时，光标上拿着的那堆服务端还算在光标里，先收回背包。
    // 直接存光标上那堆的命令除外。
    if ops.iter().any(|(_, op)| match op {
        VaultOp::Put { slot, .. } => *slot != VAULT_CURSOR,
        VaultOp::Gear(_) => true,
        _ => false,
    }) {
        if let Some(key) = session.send(SessionCmd::GridClear) {
            inv.pending.insert(key);
        }
    }
    for (pos, op) in ops {
        if let Some(key) = session.send(SessionCmd::Vault { pos, op }) {
            inv.pending.insert(key);
            inv.vault.dirty = true;
        }
    }
    if !inv.settled() {
        return;
    }
    if let Some(pos) = vui.take_port_query() {
        session.query_vault([pos.x, pos.y, pos.z], None);
    }
    let Some(pos) = vui.online_vault_pos() else {
        inv.vault.dirty = false;
        inv.vault.since_ms = 0.0;
        return;
    };
    inv.vault.since_ms += dt * 1000.0;
    inv.vault.dirty |= vui.take_vault_refresh();
    if inv.vault.dirty || inv.vault.since_ms >= REFRESH_MS {
        inv.vault.dirty = false;
        inv.vault.since_ms = 0.0;
        session.query_vault([pos.x, pos.y, pos.z], vui.online_plan_ask());
    }
}

impl Play {
    /// 库网终端的联机事件。
    pub(in crate::voxel_app) fn on_vault_event(&mut self, ev: SessionEvent) {
        match ev {
            SessionEvent::VaultContents { pos, view } => self.on_vault_contents(pos, view),
            SessionEvent::VaultQueryFailed { pos, error } => self.on_vault_failed(pos, &error),
            _ => {}
        }
    }

    /// 服务端终端内容到了。
    fn on_vault_contents(&mut self, pos: [i32; 3], view: Option<TerminalView>) {
        let pos = BlockPos::new(pos[0], pos[1], pos[2]);
        if let Some(RemotePage::Port { fluid, item }) = view.as_ref().and_then(|v| v.page.as_ref())
        {
            let asked = self.vui.port_asked();
            let notice = self.game.port_notice(pos, fluid, item, asked);
            self.push_notice(notice);
            return;
        }
        if let Some(RemotePage::Bulk {
            layers,
            item,
            used,
            cap,
            void_overflow,
        }) = view.as_ref().and_then(|v| v.page.as_ref())
        {
            self.remote_inv.vault.awaiting = None;
            let notice = self
                .game
                .bulk_notice(*layers, item, *used, *cap, *void_overflow);
            self.push_notice(notice);
            return;
        }
        if let Some(RemotePage::Signal {
            item,
            target,
            level,
        }) = view.as_ref().and_then(|v| v.page.as_ref())
        {
            self.remote_inv.vault.awaiting = None;
            let notice = self.game.signal_port_notice(item, *target, *level);
            self.push_notice(notice);
            return;
        }
        let open = self.remote_inv.vault.awaiting == Some(pos);
        if open {
            self.remote_inv.vault.awaiting = None;
            if view.is_none() {
                self.push_notice(tr("desk.net.vault_offline"));
            }
        } else if !self.remote_inv.settled() {
            // 还有命令在途时这份是旧快照，落定后会再取一次。
            return;
        }
        self.vui.adopt_remote_vault(&self.game, pos, view, open);
    }

    /// 终端查询失败。
    fn on_vault_failed(&mut self, pos: [i32; 3], error: &str) {
        if self.remote_inv.vault.awaiting == Some(BlockPos::new(pos[0], pos[1], pos[2])) {
            self.remote_inv.vault.awaiting = None;
            self.push_notice(tr_args("desk.net.vault_failed", &[("error", error)]));
        }
    }
}
