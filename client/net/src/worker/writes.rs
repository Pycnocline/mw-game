//! 按发送顺序保留一条在途写操作。只有核账查询可以把请求级错误转成业务拒绝。

use super::Worker;
use crate::{CommandFailure, PredictionId, SessionEvent, SessionState};
use mw_network::authority::{AuthorityCommand, CommandOutcome};
use mw_network::dimension::DimScope;
use mw_network::RequestError;
use mw_session::OpId;
use mw_world::ChunkPos;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

const MAX_RETRIES: u32 = 4;

pub(super) struct Pending {
    pub(super) prediction: PredictionId,
    pub(super) op: OpId,
    pub(super) cmd: AuthorityCommand,
    /// 发出时的维度与代次。重试与核账必须沿用，回执摘要含它。
    pub(super) scope: DimScope,
    pub(super) retries: u32,
}

impl Worker {
    pub(super) fn next_scene_op(&mut self) -> OpId {
        OpId(
            self.scene_op
                .fetch_add(1, Ordering::Relaxed)
                .saturating_add(1),
        )
    }

    /// 收到却装不上的区块：计入统计，同一个原因只在日志里写一次。
    pub(super) fn reject_chunk(&mut self, pos: ChunkPos, err: &dyn std::fmt::Display) {
        self.client.session().traffic().rejected("chunks");
        let why = format!("{err:#}");
        if self.rejected.as_deref() != Some(why.as_str()) {
            eprintln!("区块 {pos:?} 装不上，会隔几秒重试：{why}");
            self.rejected = Some(why);
        }
    }

    pub(super) fn stop_on_protocol_error(&mut self, code: Option<RequestError>) -> bool {
        let Some(reason @ (RequestError::Incompatible | RequestError::Unknown(_))) = code else {
            return false;
        };
        self.connected = false;
        self.outbox.pause();
        self.next_retry_at = None;
        self.emit(SessionEvent::StateChanged(SessionState::Disconnected {
            reason: reason.to_string(),
        }));
        true
    }

    /// 把已经交来的操作都发掉。停住或没连着时不发。
    pub(super) async fn flush_ops(&mut self) {
        if self.held {
            return;
        }
        self.flush_queued_cmds().await;
        self.flush_srv_cmds().await;
        self.flush_chat().await;
    }

    pub(super) async fn flush_queued_cmds(&mut self) {
        while self.connected && self.in_flight.is_none() {
            let Some((prediction, cmd)) = self.queued_cmds.pop_front() else {
                break;
            };
            let submit = cmd.encode().map_err(|e| e.to_string()).and_then(|raw| {
                self.outbox
                    .submit(raw)
                    .map_err(|e| format!("outbox: {e:?}"))
            });
            let (op, _) = match submit {
                Ok(ids) => ids,
                Err(error) => {
                    self.emit(SessionEvent::CommandErr {
                        prediction,
                        op: None,
                        failure: CommandFailure::NotSent,
                        error,
                    });
                    continue;
                }
            };
            self.send_op(Pending {
                prediction,
                op,
                cmd,
                scope: self.client.scope(),
                retries: 0,
            })
            .await;
        }
    }

    // 重连先核对原号，旧实例和不明结果均不得自动执行。
    pub(super) async fn recover_pending(&mut self, same_instance: bool) {
        let _ = self.outbox.resume();
        if !same_instance {
            for (prediction, _) in std::mem::take(&mut self.queued_cmds) {
                self.emit(SessionEvent::CommandErr {
                    prediction,
                    op: None,
                    failure: CommandFailure::NotSent,
                    error: "connection changed before command was sent".into(),
                });
            }
        }
        if let Some(pending) = self.in_flight.take() {
            let retry = same_instance && (1..=MAX_RETRIES).contains(&pending.retries);
            if let Some(pending) = self.query(pending, retry).await {
                self.send_op(pending).await;
            }
        }
    }

    pub(super) async fn send_op(&mut self, mut pending: Pending) {
        match self
            .client
            .submit_command_in(self.cfg.mode, pending.op, &pending.scope, &pending.cmd)
            .await
        {
            Ok((_, receipt)) => self.finish(pending, CommandOutcome::Applied(receipt)).await,
            Err(err) => {
                let code = RequestError::of(&err);
                if code == Some(RequestError::StaleDimension) {
                    // 服务端在占用操作号之前就拒绝了它，命令没有执行。取回新作用域后由主线程撤销预测，
                    // 改块须以新操作号按新作用域重发。
                    self.recover_dimension(code).await;
                    self.finish(pending, CommandOutcome::NotExecuted).await;
                } else if self.stop_on_protocol_error(code) {
                    pending.retries = 0;
                    self.in_flight = Some(pending);
                } else if code.is_some_and(RequestError::is_retryable)
                    && pending.retries < MAX_RETRIES
                {
                    let backoff = Duration::from_millis(500 << pending.retries);
                    pending.retries += 1;
                    self.in_flight = Some(pending);
                    self.backoff_ms = backoff.as_millis() as u64;
                    self.enter_reconnect(err.to_string());
                } else if code.is_none() {
                    pending.retries = 0;
                    self.in_flight = Some(pending);
                    self.enter_reconnect(err.to_string());
                } else {
                    self.query(pending, false).await;
                }
            }
        }
    }

    async fn query(&mut self, mut pending: Pending, retry: bool) -> Option<Pending> {
        match self
            .client
            .query_command_in(self.cfg.mode, pending.op, &pending.scope, &pending.cmd)
            .await
        {
            Ok(CommandOutcome::Unknown) if retry => return Some(pending),
            Ok(outcome) => self.finish(pending, outcome).await,
            Err(err) => {
                let code = RequestError::of(&err);
                if matches!(
                    code,
                    Some(RequestError::Rejected | RequestError::ResyncRequired)
                ) {
                    self.finish(pending, CommandOutcome::Unknown).await;
                } else {
                    if !retry {
                        pending.retries = 0;
                    }
                    self.in_flight = Some(pending);
                    if !self.stop_on_protocol_error(code) {
                        self.enter_reconnect(err.to_string());
                    }
                }
            }
        }
        None
    }

    async fn finish(&mut self, pending: Pending, outcome: CommandOutcome) {
        let Pending {
            prediction,
            op,
            cmd,
            ..
        } = pending;
        self.outbox.on_result(op);
        match outcome {
            CommandOutcome::Applied(receipt) => self.emit(SessionEvent::CommandAck {
                prediction,
                op,
                receipt,
            }),
            CommandOutcome::NotExecuted => {
                self.emit(SessionEvent::CommandErr {
                    prediction,
                    op: Some(op),
                    failure: CommandFailure::NotExecuted,
                    error: "command not executed".to_owned(),
                });
                return;
            }
            CommandOutcome::Unknown => self.emit(SessionEvent::CommandErr {
                prediction,
                op: Some(op),
                failure: CommandFailure::Unknown,
                error: "command outcome unknown, refreshing authoritative state".to_owned(),
            }),
        }
        // 重生：位置由服务端定。回执之后取回权威位置，按入场处理（暂停上报、等碰撞区块）。
        if matches!(cmd, AuthorityCommand::Respawn) {
            match self.client.fetch_spawn(self.cfg.mode).await {
                Ok(spawn) => self.install_spawn(spawn.feet),
                Err(e) => self.enter_reconnect(e.to_string()),
            }
            self.last_inv_at = Instant::now() - Duration::from_secs(10);
            return;
        }
        // 背包、拾取、攻击、合成、清格、丢出、载具与创造取物不改某个已知区块的方块，掉落随后续场景同步到达。背包本身下一轮轮询取回。
        self.last_inv_at = Instant::now() - Duration::from_secs(10);
        if matches!(
            cmd,
            AuthorityCommand::Inv { .. }
                | AuthorityCommand::Pickup { .. }
                | AuthorityCommand::Eat { .. }
                | AuthorityCommand::Attack { .. }
                | AuthorityCommand::Vehicle { .. }
                | AuthorityCommand::Deck(_)
                | AuthorityCommand::Craft { .. }
                | AuthorityCommand::GridClear
                | AuthorityCommand::Throw { .. }
                | AuthorityCommand::Palette { .. }
                | AuthorityCommand::Intent { .. }
        ) || cmd.in_craft()
        {
            return;
        }
        // 先给主线程标记等待核对。只有后续的完整场景能取代预测，不能用地形修订和场景修订交叉比较。
        let pos = cmd.chunk_pos();
        self.cooldowns.remove(&pos);
        self.views.remove(&pos);
        self.refetch_now(pos).await;
    }
}
