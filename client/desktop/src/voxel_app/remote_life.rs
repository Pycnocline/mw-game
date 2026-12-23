//! 联机事件与场景只读投影的类型转换。
use super::Play;
use crate::overlay::NetBadgeKind;
use mw_net::{SceneDrop, WildlifeView};
use mw_net::{SessionState, Transport};
use mw_play::{RemoteActor, RemoteDrop};
use mw_ui::i18n::{tr, tr_args};
use mw_world::{Chunk, ChunkPos};

impl Play {
    pub(super) fn apply_net_state(&mut self, state: SessionState) {
        if !matches!(state, SessionState::Connected { .. }) {
            self.game.reset_remote_life();
            self.game.suspend_remote();
        }
        self.peers.connection(&state);
        match state {
            SessionState::Connecting => {
                self.overlay.set_net_status(
                    NetBadgeKind::Connecting,
                    tr("desk.net.connecting"),
                    None,
                    false,
                );
            }
            SessionState::Connected { transport, rtt_ms } => {
                let name = match transport {
                    Transport::Quic => "QUIC",
                    Transport::Tcp => "TCP",
                    Transport::Local => "LOCAL",
                };
                self.overlay.set_net_status(
                    NetBadgeKind::Connected,
                    tr_args(
                        "desk.net.connected",
                        &[("transport", name), ("rtt", &rtt_ms.to_string())],
                    ),
                    None,
                    false,
                );
                self.sync_cursor();
            }
            SessionState::Reconnecting {
                attempt,
                backoff_ms,
                last_error,
            } => {
                let badge = tr_args(
                    "desk.net.reconnecting",
                    &[("attempt", &attempt.to_string())],
                );
                let detail = tr_args(
                    "desk.net.modal_attempt",
                    &[
                        ("attempt", &attempt.to_string()),
                        ("backoff", &backoff_ms.to_string()),
                        ("error", &last_error),
                    ],
                );
                self.overlay
                    .set_net_status(NetBadgeKind::Reconnecting, badge, Some(detail), true);
                self.sync_cursor();
            }
            SessionState::Disconnected { reason } => {
                self.overlay.set_net_status(
                    NetBadgeKind::Disconnected,
                    tr("desk.net.disconnected"),
                    Some(reason),
                    true,
                );
                self.sync_cursor();
            }
        }
    }

    pub(super) fn install_scene(
        &mut self,
        pos: ChunkPos,
        revision: u64,
        chunk: Chunk,
        drops: Vec<SceneDrop>,
    ) {
        if self.game.apply_remote_scene_for_box(
            pos,
            revision,
            chunk,
            drops.into_iter().map(scene_drop),
            self.vui.open_box_pos(),
        ) {
            self.remote_inv.chest_dirty = true;
        }
    }
    pub(super) fn install_wildlife(&mut self, view: WildlifeView) {
        self.game.apply_remote_wildlife(
            view.serial,
            view.revision,
            view.env,
            view.actors.into_iter().map(|a| RemoteActor {
                id: a.id,
                kind: a.kind,
                pos_mm: a.pos_mm,
                vel_mm_s: a.vel_mm_s,
                yaw_mdeg: a.yaw_mdeg,
                hurt_seq: a.hurt_seq,
            }),
        );
    }
}

impl Play {
    /// 服务端通知本玩家死亡：记死亡点、写聊天，并提示死因与遗物箱。
    ///
    /// 显示与单机相同的死亡画面，按重生键发 `Respawn` 给服务端；本机不自行重生，
    /// 落点以服务端确认后给出的位置为准。
    pub(super) fn on_remote_death(
        &mut self,
        relic: Option<[i32; 3]>,
        cause: mw_play::DamageSource,
    ) {
        let death = self.game.remote_death(relic, cause);
        self.vui.ui.close_for_death();
        self.overlay.on_death(&death);
        self.sync_cursor();
        let cause = death.source.cause();
        self.set_notice(tr_args("desk.net.died", &[("cause", cause)]));
    }
}

/// 服务端场景里的一堆掉落物，换成游戏本体认的样子。
pub(super) fn scene_drop(d: SceneDrop) -> RemoteDrop {
    RemoteDrop {
        id: d.id,
        item: d.item,
        pos_mm: d.pos_mm,
        local_pos_mm: d.local_pos_mm,
        dim: d.dim,
        space_id: d.space_id,
        frame: d.frame,
        time_ms: d.time_ms,
        version: d.version,
        count: d.count,
    }
}
