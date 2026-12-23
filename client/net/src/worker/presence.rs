//! 位置上报：后台任务按固定节奏发出还没确认的整段路，不等上一次的回复，也不等挖放。
//!
//! 主循环负责领租约、离场和出错后的恢复；任务只管收发。同一段路会重复出现在几帧里，服务端按
//! 编号去重，所以回复乱序或丢失都不要紧。
use super::presence_meta::{send_point, send_trail, StampTracker};
use super::{Duration, Instant, SessionEvent, Worker};
use crate::trail::Unconfirmed;
use crate::PlayerPose;
use mw_network::authority::{LiveClient, PlayerMove, Presence};
use mw_network::{Mode, RequestError, Transport};
use std::sync::{mpsc, Arc};
use tokio::sync::{mpsc as tokio_mpsc, watch};
use tokio::task::JoinSet;

/// 多久报一次。
const INTERVAL: Duration = Duration::from_millis(70);
/// QUIC 上同时在途的上报。往返再长也差不多每个间隔都有一份到达。
const IN_FLIGHT: usize = 6;

/// 有效的租约和它对应的入场序号。租约为零时不上报。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Lease {
    id: u64,
    serial: u64,
}

struct Outcome {
    lease: Lease,
    result: Result<[f32; 3], anyhow::Error>,
}

#[derive(Default)]
pub(super) struct Updates {
    pub(super) pose: Option<watch::Receiver<(u64, Option<PlayerPose>)>>,
    pub(super) trail: Option<watch::Receiver<Unconfirmed>>,
    pub(super) spawn_serial: u64,
    lease: u64,
    stamps: StampTracker,
    /// 主循环跑起来后才有；测试直接驱动时为空，在主循环里原地收发。
    mover: Option<Mover>,
}

impl Updates {
    /// 服务端已经给了在场租约。
    pub(super) fn joined(&self) -> bool {
        self.lease != 0
    }

    /// 租约、入场序号或连接状态变了，告诉后台任务。
    pub(super) fn tell_mover(&self, connected: bool) {
        if let Some(mover) = &self.mover {
            let id = if connected { self.lease } else { 0 };
            let serial = self.spawn_serial;
            mover.lease.send_if_modified(|now| {
                let next = Lease { id, serial };
                std::mem::replace(now, next) != next
            });
        }
    }

    fn unconfirmed(&self) -> Option<Unconfirmed> {
        let now = self.trail.as_ref()?.borrow().clone();
        (now.serial == self.spawn_serial && !now.steps.is_empty()).then_some(now)
    }
}

#[cfg(test)]
impl Updates {
    pub(super) fn lease(&self) -> u64 {
        self.lease
    }
}

struct Mover {
    lease: watch::Sender<Lease>,
    done: tokio_mpsc::UnboundedReceiver<Outcome>,
    task: tokio::task::JoinHandle<()>,
}

impl Drop for Mover {
    fn drop(&mut self) {
        self.task.abort();
    }
}

struct Sender {
    client: Arc<LiveClient>,
    mode: Mode,
    trail: watch::Receiver<Unconfirmed>,
    lease: watch::Receiver<Lease>,
    stamps: StampTracker,
    events: mpsc::Sender<SessionEvent>,
    done: tokio_mpsc::UnboundedSender<Outcome>,
}

impl Sender {
    async fn run(self) {
        let mut ticker = tokio::time::interval(INTERVAL);
        ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        let mut flying = JoinSet::new();
        let (mut sent, mut newest, mut limit) = (0u64, 0u64, IN_FLIGHT);
        loop {
            tokio::select! {
                _ = ticker.tick() => {
                    let lease = *self.lease.borrow();
                    let trail = self.trail.borrow().clone();
                    let ready = lease.id != 0 && lease.serial == trail.serial;
                    if !ready || trail.steps.is_empty() || flying.len() >= limit {
                        continue;
                    }
                    sent += 1;
                    let (client, mode, n) = (self.client.clone(), self.mode, sent);
                    let stamps = self.stamps.clone();
                    let allow_point = flying.is_empty();
                    flying.spawn(async move {
                        let reply =
                            send_trail(&client, mode, lease.id, &trail, &stamps, allow_point).await;
                        (n, lease, reply)
                    });
                }
                Some(finished) = flying.join_next(), if !flying.is_empty() => {
                    let Ok((n, lease, reply)) = finished else {
                        continue;
                    };
                    if lease != *self.lease.borrow() {
                        continue;
                    }
                    let result = match reply {
                        // 更晚发出的那份已经到了，这份没有新内容。
                        Ok(_) if n < newest => continue,
                        Ok((transport, reply, out_meta)) => {
                            newest = n;
                            self.stamps.observe(out_meta.as_ref());
                            // TCP 上一条连接一次只走一个请求，多发只会排队变旧。
                            limit = if transport == Transport::Tcp { 1 } else { IN_FLIGHT };
                            Ok(publish(&self.events, reply))
                        }
                        // 服务端忙或这一次超时：下一次照样带着整段路。
                        Err(e) if passing(&e) => continue,
                        Err(e) => Err(e),
                    };
                    if self.done.send(Outcome { lease, result }).is_err() {
                        return;
                    }
                }
            }
        }
    }
}

fn passing(error: &anyhow::Error) -> bool {
    matches!(
        RequestError::of(error),
        Some(RequestError::Busy | RequestError::Timeout)
    )
}

/// 把回复交给主线程，返回服务端承认的脚底位置。
fn publish(events: &mpsc::Sender<SessionEvent>, reply: Presence) -> [f32; 3] {
    if let Some(held) = reply.held {
        let _ = events.send(SessionEvent::Held(held));
    }
    let _ = events.send(SessionEvent::Presence {
        settled: (reply.sequence, reply.turn),
        own: reply.pose,
        correction: None,
        players: reply.players,
        received: Instant::now(),
    });
    reply.pose.feet
}

impl Worker {
    /// 起后台上报任务。
    pub(super) fn start_mover(&mut self, trail: watch::Receiver<Unconfirmed>) {
        self.presence.trail = Some(trail.clone());
        let (lease, leases) = watch::channel(Lease::default());
        let (done_tx, done) = tokio_mpsc::unbounded_channel();
        let sender = Sender {
            client: self.client.clone(),
            mode: self.cfg.mode,
            trail,
            lease: leases,
            stamps: self.presence.stamps.clone(),
            events: self.event_tx.clone(),
            done: done_tx,
        };
        self.presence.mover = Some(Mover {
            lease,
            done,
            task: tokio::spawn(sender.run()),
        });
    }

    pub(super) async fn leave_presence(&mut self) {
        let lease = std::mem::take(&mut self.presence.lease);
        self.presence.tell_mover(false);
        if lease != 0 {
            let leave = PlayerMove {
                lease,
                sequence: 1,
                pose: None,
            };
            let _ = send_point(&self.client, self.cfg.mode, leave, &self.presence.stamps).await;
        }
    }

    /// 需要时领租约，再处理后台任务的结果。
    pub(super) async fn poll_presence(&mut self) {
        // 传送清空了碰撞基线。主线程接收新位置前的旧路不能把玩家推回去，
        // 等待脚下区块时暂停上报并保留租约，真正断线或过期才离场。
        let Some(trail) = self.presence.unconfirmed().filter(|_| self.connected) else {
            self.finish_moves().await;
            return;
        };
        if self.presence.lease == 0 {
            match send_point(
                &self.client,
                self.cfg.mode,
                PlayerMove::default(),
                &self.presence.stamps,
            )
            .await
            {
                Ok((_, reply)) => self.presence.lease = reply.lease,
                Err(e) => {
                    self.enter_reconnect(e.to_string());
                    return;
                }
            }
        }
        self.presence.tell_mover(self.connected);
        if self.presence.mover.is_none() {
            match send_trail(
                &self.client,
                self.cfg.mode,
                self.presence.lease,
                &trail,
                &self.presence.stamps,
                true,
            )
            .await
            {
                Ok((_, reply, out_meta)) => {
                    self.presence.stamps.observe(out_meta.as_ref());
                    let feet = publish(&self.event_tx, reply);
                    self.update_server_chunk_center(feet);
                }
                Err(e) if passing(&e) => {}
                Err(e) => self.move_failed(e).await,
            }
        }
        self.finish_moves().await;
    }

    async fn finish_moves(&mut self) {
        while let Some(Ok(done)) = self.presence.mover.as_mut().map(|m| m.done.try_recv()) {
            let now = Lease {
                id: self.presence.lease,
                serial: self.presence.spawn_serial,
            };
            if !self.connected || done.lease != now {
                continue;
            }
            match done.result {
                Ok(feet) => self.update_server_chunk_center(feet),
                Err(e) => self.move_failed(e).await,
            }
        }
    }

    async fn move_failed(&mut self, e: anyhow::Error) {
        // 玩家已换维度：位姿没有生效，回复也已丢弃。取回新作用域后按新落点重新上报。
        if self.recover_dimension(RequestError::of(&e)).await {
            return;
        }
        if RequestError::of(&e) == Some(RequestError::Rejected) {
            self.presence.lease = 0;
        }
        self.enter_reconnect(e.to_string());
    }
}
