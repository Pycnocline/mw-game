//! 开车时的按键：按固定节奏发出还没确认的那些，不等上一份的回复。没在开车时不发。
use super::vehicles::Watching;
use super::{Duration, SessionEvent, Worker};
use crate::HelmAsk;
use mw_network::Transport;
use tokio::sync::watch;
use tokio::task::JoinSet;
use tokio::time::MissedTickBehavior;

/// 多久报一次。
const INTERVAL: Duration = Duration::from_millis(50);
/// QUIC 上同时在途几份。往返再长也差不多每个间隔都有一份到达。
const IN_FLIGHT: usize = 10;

impl Worker {
    pub(super) fn send_helm(&self, mut ask: watch::Receiver<Option<HelmAsk>>) -> Watching {
        let client = std::sync::Arc::new(self.client.vehicles());
        let (mode, events) = (self.cfg.mode, self.event_tx.clone());
        Watching::new(tokio::spawn(async move {
            let mut ticker = tokio::time::interval(INTERVAL);
            ticker.set_missed_tick_behavior(MissedTickBehavior::Delay);
            let (mut flying, mut limit) = (JoinSet::new(), IN_FLIGHT);
            loop {
                tokio::select! {
                    _ = ticker.tick() => {
                        let now = ask.borrow_and_update().clone();
                        let Some(now) = now else {
                            if flying.is_empty() && ask.changed().await.is_err() {
                                return;
                            }
                            continue;
                        };
                        if flying.len() < limit {
                            let client = client.clone();
                            flying.spawn(async move { client.steer(mode, &now).await });
                        }
                    }
                    Some(done) = flying.join_next(), if !flying.is_empty() => {
                        // 丢一份不要紧，下一份照样带着；掉线由别的请求发现。
                        let Ok(Ok((transport, tell))) = done else {
                            continue;
                        };
                        limit = if transport == Transport::Tcp { 1 } else { IN_FLIGHT };
                        let gone = tell.is_some_and(|t| events.send(SessionEvent::Helm(t)).is_err());
                        if gone {
                            return;
                        }
                    }
                }
            }
        }))
    }
}
