//! 服务端死亡通知的轮询。服务端只保存每名玩家最近一次死亡的通知，按序号轮询；
//! 序号不大于已见过的就是没有新死亡。同一序号只发一次事件，重连后不重复。

use super::Worker;
use crate::SessionEvent;
use mw_network::authority::DeathNotice;
use mw_network::RequestError;
use std::time::Instant;

impl Worker {
    pub(super) async fn poll_death(&mut self) {
        self.last_death_at = Instant::now();
        match self
            .client
            .fetch_death(self.cfg.mode, self.death_seen)
            .await
        {
            Ok((_, notice)) => self.note_death(notice),
            Err(err) => {
                if !self.stop_on_protocol_error(RequestError::of(&err)) {
                    self.enter_reconnect(err.to_string());
                }
            }
        }
    }

    /// 只在序号严格大于已见过的最大序号时发出事件。
    pub(super) fn note_death(&mut self, notice: DeathNotice) {
        if notice.seq <= self.death_seen {
            return;
        }
        self.death_seen = notice.seq;
        self.emit(SessionEvent::Died {
            seq: notice.seq,
            relic: notice.relic,
            moved: notice.moved,
        });
    }
}
