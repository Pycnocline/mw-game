//! 服务端权威背包的轮询结果。只在玩家修订或模式变化时发出事件，网络层只搬运字节。

use super::Worker;
use crate::SessionEvent;
use mw_network::authority::InvSnapshot;

impl Worker {
    pub(super) fn apply_inventory(&mut self, snap: InvSnapshot) {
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
}
