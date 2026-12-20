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
                self.grab(false);
            }
            SessionState::Disconnected { reason } => {
                self.overlay.set_net_status(
                    NetBadgeKind::Disconnected,
                    tr("desk.net.disconnected"),
                    Some(reason),
                    true,
                );
                self.grab(false);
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
        self.game.apply_remote_scene(
            pos,
            revision,
            chunk,
            drops.into_iter().map(|d| RemoteDrop {
                id: d.id,
                item: d.item,
                pos_mm: d.pos_mm,
                count: d.count,
            }),
        );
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
            }),
        );
    }
}

impl Play {
    /// 服务端通知本玩家死亡：记死亡点、写聊天，并提示死因与遗物箱。
    ///
    /// 服务端目前没有重生命令，所以不显示“按 Enter 重生”的死亡画面，也不在本机重生：
    /// 本机重生会把玩家挪到本机算出的出生点，与服务端记录的位置对不上。位置以服务端上报为准。
    pub(super) fn on_remote_death(&mut self, relic: Option<[i32; 3]>) {
        let death = self.game.remote_death(relic);
        self.overlay.on_death(&death);
        let cause = death.source.cause();
        self.set_notice(tr_args("desk.net.died", &[("cause", cause)]));
    }
}
