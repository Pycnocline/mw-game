//! 容器内容查询：按坐标排队，连上后逐个向服务端取回权威内容。网络层只搬运字节。

use super::Worker;
use crate::SessionEvent;
use mw_network::RequestError;

/// 等待发出的查询上限，超出的新查询立即报失败，避免界面狂点撑大队列。
pub(super) const MAX_QUEUED_CHESTS: usize = 64;

impl Worker {
    /// 入队；队列里已有同一坐标则合并，队列满则立即报失败。
    pub(super) fn enqueue_chest_query(&mut self, pos: [i32; 3]) {
        if self.queued_chests.contains(&pos) {
            return;
        }
        if self.queued_chests.len() >= MAX_QUEUED_CHESTS {
            self.emit(SessionEvent::ChestQueryFailed {
                pos,
                error: "too many pending container queries".to_owned(),
            });
            return;
        }
        self.queued_chests.push_back(pos);
    }

    pub(super) async fn flush_chest_queries(&mut self) {
        while self.connected {
            let Some(pos) = self.queued_chests.pop_front() else {
                break;
            };
            match self.client.fetch_container(self.cfg.mode, pos).await {
                Ok((_, snap)) => self.emit(SessionEvent::ChestContents {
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
                    self.emit(SessionEvent::ChestQueryFailed {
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
