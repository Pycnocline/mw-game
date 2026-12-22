//! 同一时刻只有一个在途移动。长批次地形请求之间也检查心跳期限。
use super::{Duration, Instant, SessionEvent, Worker};
use crate::PlayerPose;
use mw_network::authority::PlayerMove;
use tokio::sync::watch;

#[derive(Default)]
pub(super) struct Updates {
    pub(super) pose: Option<watch::Receiver<(u64, Option<PlayerPose>)>>,
    pub(super) spawn_serial: u64,
    last: Option<Instant>,
    lease: u64,
    sequence: u64,
}

impl Updates {
    /// 服务端已经给了在场租约。
    pub(super) fn joined(&self) -> bool {
        self.lease != 0
    }
}

#[cfg(test)]
impl Updates {
    pub(super) fn lease(&self) -> u64 {
        self.lease
    }

    pub(super) fn reset_throttle(&mut self) {
        self.last = None;
    }
}

impl Worker {
    pub(super) async fn leave_presence(&mut self) {
        let lease = std::mem::take(&mut self.presence.lease);
        let sequence = std::mem::take(&mut self.presence.sequence);
        if lease != 0 {
            let leave = PlayerMove {
                lease,
                sequence: sequence.saturating_add(1),
                pose: None,
            };
            let _ = self.client.update_presence(self.cfg.mode, leave).await;
        }
    }

    pub(super) async fn poll_presence(&mut self) {
        if !self.connected
            || self
                .presence
                .last
                .is_some_and(|t| t.elapsed() < Duration::from_millis(70))
        {
            return;
        }
        self.presence.last = Some(Instant::now());
        // 传送清空了碰撞基线。主线程接收新位置前的旧帧不能把玩家推回去，
        // 等待脚下区块时暂停上报并保留租约，真正断线或过期才离场。
        let Some(pose) = self.presence.pose.as_ref().and_then(|p| {
            let (serial, pose) = *p.borrow();
            pose.filter(|_| serial == self.presence.spawn_serial)
        }) else {
            return;
        };
        if self.presence.lease == 0 {
            match self
                .client
                .update_presence(self.cfg.mode, PlayerMove::default())
                .await
            {
                Ok((_, reply)) => {
                    self.presence.lease = reply.lease;
                    self.presence.sequence = 0;
                }
                Err(e) => {
                    self.enter_reconnect(e.to_string());
                    return;
                }
            }
        }
        let Some(sequence) = self.presence.sequence.checked_add(1) else {
            self.leave_presence().await;
            return;
        };
        self.presence.sequence = sequence;
        let movement = PlayerMove {
            lease: self.presence.lease,
            sequence,
            pose: Some(pose),
        };
        match self.client.update_presence(self.cfg.mode, movement).await {
            Ok((_, reply)) => {
                if let Some(held) = reply.held {
                    self.emit(SessionEvent::Held(held));
                }
                self.update_server_chunk_center(reply.pose.feet);
                self.emit(SessionEvent::Presence {
                    correction: rejected(&pose, &reply.pose).then_some(reply.pose),
                    players: reply.players,
                    received: Instant::now(),
                });
            }
            // 服务端忙或这一次超时：下一次上报接着用同一租约。
            Err(e)
                if matches!(
                    mw_network::RequestError::of(&e),
                    Some(mw_network::RequestError::Busy | mw_network::RequestError::Timeout)
                ) => {}
            Err(e) => {
                // 玩家已换维度：位姿没有生效，回复也已丢弃。取回新作用域后按新落点重新上报。
                if self
                    .recover_dimension(mw_network::RequestError::of(&e))
                    .await
                {
                    return;
                }
                if mw_network::RequestError::of(&e) == Some(mw_network::RequestError::Rejected) {
                    self.presence.lease = 0;
                }
                self.enter_reconnect(e.to_string());
            }
        }
    }
}

/// 服务端没有采纳上报的位置。站在会动的结构上时只比格子坐标，主世界坐标由服务端重算，总有出入。
/// 允许极小浮点容差（1e-3 格），避免接缝回卷或舍入抖动触发伪拉回。
fn rejected(sent: &PlayerPose, kept: &PlayerPose) -> bool {
    const EPS: f32 = 1e-3;
    let close = |a: [f32; 3], b: [f32; 3]| (0..3).all(|i| (a[i] - b[i]).abs() <= EPS);
    match (sent.aboard, kept.aboard) {
        (Some(a), Some(b)) => a.space != b.space || !close(a.feet, b.feet),
        (None, None) => !close(sent.feet, kept.feet),
        _ => true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mw_network::authority::Aboard;

    #[test]
    fn a_turning_deck_is_not_a_correction() {
        let at = |space, x| PlayerPose {
            aboard: Some(Aboard {
                space,
                feet: [x, 0., 0.],
                ..Default::default()
            }),
            ..Default::default()
        };
        let moved = PlayerPose {
            feet: [9., 0., 0.],
            ..at(1, 2.)
        };
        assert!(!rejected(&at(1, 2.), &moved));
        assert!(!rejected(&at(1, 2.), &at(1, 2.0004)));
        assert!(rejected(&at(1, 2.), &at(1, 3.)));
        assert!(rejected(&at(1, 2.), &at(2, 2.)));
        assert!(rejected(&at(1, 2.), &PlayerPose::default()));
        assert!(rejected(&PlayerPose::default(), &at(1, 2.)));
        assert!(!rejected(&PlayerPose::default(), &PlayerPose::default()));
    }
}
