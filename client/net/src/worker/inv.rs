//! 服务端权威背包的轮询。只在玩家修订或模式变化时发出事件，网络层只搬运字节。

use super::Worker;
use crate::SessionEvent;
use mw_network::RequestError;
use std::time::Instant;

impl Worker {
    pub(super) async fn poll_inventory(&mut self) {
        self.last_inv_at = Instant::now();
        match self.client.fetch_inventory(self.cfg.mode).await {
            Ok((_, snap)) => {
                let key = (snap.revision, snap.creative);
                if self.inv_rev != Some(key) {
                    self.inv_rev = Some(key);
                    self.emit(SessionEvent::Inventory {
                        revision: snap.revision,
                        creative: snap.creative,
                        data: snap.data,
                    });
                }
            }
            Err(err) => {
                if !self.stop_on_protocol_error(RequestError::of(&err)) {
                    self.enter_reconnect(err.to_string());
                }
            }
        }
    }
}
