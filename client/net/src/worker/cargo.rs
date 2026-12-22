//! 管里在途货的位置：每个同步周期按玩家位置向服务端要一份，整份交给主线程。

use super::{SessionEvent, Worker};

impl Worker {
    /// 没有位置或服务端不认这个查询时静默跳过：货物不显示，不影响其他同步。
    pub(super) async fn sync_pipe_cargo(&mut self) {
        let Some(pose) = self.presence.pose.as_ref().and_then(|p| {
            let (serial, pose) = *p.borrow();
            pose.filter(|_| serial == self.presence.spawn_serial)
        }) else {
            return;
        };
        let center = pose.feet.map(|v| v.floor() as i32);
        if let Ok((marks, faces)) = self.client.fetch_pipe_cargo(self.cfg.mode, center).await {
            self.emit(SessionEvent::PipeCargo(marks, faces));
        }
    }
}
