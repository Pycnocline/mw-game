//! 机器窗口查询：按坐标排队，连上后逐个向服务端取回权威内容。网络层只搬运字节。

use super::Worker;
use crate::SessionEvent;
use mw_network::RequestError;

/// 等待发出的查询上限，超出的新查询立即报失败，避免界面狂点撑大队列。
pub(super) const MAX_QUEUED_MACHINES: usize = 64;

impl Worker {
    /// 入队；队列里已有同一坐标则合并，队列满则立即报失败。
    pub(super) fn enqueue_machine_query(&mut self, pos: [i32; 3]) {
        if self.queued_machines.contains(&pos) {
            return;
        }
        if self.queued_machines.len() >= MAX_QUEUED_MACHINES {
            self.emit(SessionEvent::MachineQueryFailed {
                pos,
                error: "too many pending machine queries".to_owned(),
            });
            return;
        }
        self.queued_machines.push_back(pos);
    }

    pub(super) async fn flush_machine_queries(&mut self) {
        while self.connected {
            let Some(pos) = self.queued_machines.pop_front() else {
                break;
            };
            match self.client.fetch_machine(self.cfg.mode, pos).await {
                Ok((_, snap)) => self.emit(SessionEvent::MachineContents {
                    pos,
                    revision: snap.revision,
                    data: snap.data,
                }),
                Err(err) => {
                    // 业务拒绝与可重试的忙、超时只让这一条查询失败；其余错误按连接问题处理。
                    let code = RequestError::of(&err);
                    let local = code.is_some_and(|c| {
                        c == RequestError::Rejected || RequestError::is_retryable(c)
                    });
                    self.emit(SessionEvent::MachineQueryFailed {
                        pos,
                        error: err.to_string(),
                    });
                    if !local && !self.stop_on_protocol_error(code) {
                        self.enter_reconnect(err.to_string());
                    }
                }
            }
        }
    }
}
