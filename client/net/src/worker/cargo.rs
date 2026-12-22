//! 管里在途货的位置：每个同步周期按玩家位置向服务端要一份，整份交给主线程。

use super::polls::Polled;
use super::Worker;
use std::future::Future;

impl Worker {
    /// 没有位置或服务端不认这个查询时静默跳过：货物不显示，不影响其他同步。
    pub(super) fn cargo_job(&self) -> Option<impl Future<Output = Polled> + Send + 'static> {
        let (serial, pose) = *self.presence.pose.as_ref()?.borrow();
        let pose = pose.filter(|_| serial == self.presence.spawn_serial)?;
        let center = pose.feet.map(|v| v.floor() as i32);
        let (client, mode) = (self.client.clone(), self.cfg.mode);
        Some(async move { Polled::Cargo(client.fetch_pipe_cargo(mode, center).await.ok()) })
    }
}
