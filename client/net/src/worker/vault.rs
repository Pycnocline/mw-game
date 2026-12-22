//! 库网终端查询：只留最新要看的那一个，连上后向服务端取回。

use super::Worker;
use crate::SessionEvent;
use mw_network::RequestError;

impl Worker {
    /// 依次发出各类窗口查询；中途断线就停。
    pub(super) async fn flush_window_queries(&mut self) {
        if self.connected {
            self.flush_chest_queries().await;
        }
        if self.connected {
            self.flush_machine_queries().await;
        }
        if self.connected {
            self.flush_vault_query().await;
        }
    }

    async fn flush_vault_query(&mut self) {
        let Some((pos, plan)) = self.queued_vault.take() else {
            return;
        };
        match self
            .client
            .fetch_vault(self.cfg.mode, pos, plan.as_ref())
            .await
        {
            Ok((_, snap)) => self.emit(SessionEvent::VaultContents {
                pos,
                view: snap.view,
            }),
            Err(err) => {
                // 业务拒绝与可重试的忙、超时只让这一次查询失败；其余错误按连接问题处理。
                let code = RequestError::of(&err);
                let local = code
                    .is_some_and(|c| c == RequestError::Rejected || RequestError::is_retryable(c));
                self.emit(SessionEvent::VaultQueryFailed {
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
