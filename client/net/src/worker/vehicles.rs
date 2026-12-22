//! 载具的位置查询。单独一个任务来回问，不排在区块和背包后面，车才开得顺手。
use super::{Duration, SessionEvent, Worker};
use crate::VehicleAsk;
use tokio::sync::watch;
use tokio::task::JoinHandle;

/// 附近有载具时多久问一次。
const NEAR: Duration = Duration::from_millis(50);
/// 附近没有载具时多久问一次。
const IDLE: Duration = Duration::from_millis(250);
/// 出错后隔多久再问。掉线由别的请求发现，这里不管重连。
const FAILED: Duration = Duration::from_secs(1);

/// 离开作用域时停掉任务。
pub(super) struct Watching(JoinHandle<()>);

impl Watching {
    pub(super) fn new(task: JoinHandle<()>) -> Self {
        Self(task)
    }
}

impl Drop for Watching {
    fn drop(&mut self) {
        self.0.abort();
    }
}

impl Worker {
    pub(super) fn watch_vehicles(&self, mut ask: watch::Receiver<Option<VehicleAsk>>) -> Watching {
        let client = self.client.vehicles();
        let (mode, events) = (self.cfg.mode, self.event_tx.clone());
        Watching(tokio::spawn(async move {
            loop {
                let now = ask.borrow_and_update().clone();
                let Some(now) = now else {
                    if ask.changed().await.is_err() {
                        return;
                    }
                    continue;
                };
                let pause = match client.fetch(mode, &now).await {
                    Ok(frame) => {
                        let fresh = frame.vehicles.iter().any(|v| v.blocks.is_some());
                        let near = !frame.vehicles.is_empty() || frame.driving.is_some();
                        if events.send(SessionEvent::Vehicles(frame)).is_err() {
                            return;
                        }
                        if fresh {
                            // 等主线程收下再问，免得它卡住时同一批方块反复发来。
                            let _ = tokio::time::timeout(FAILED, ask.changed()).await;
                        }
                        if near {
                            NEAR
                        } else {
                            IDLE
                        }
                    }
                    Err(_) => FAILED,
                };
                tokio::time::sleep(pause).await;
            }
        }))
    }

    /// 载具出发或停下时，地上的方块马上跟着变，不等轮到那个区块。
    pub(super) async fn fetch_urgent(&mut self) {
        for pos in std::mem::take(&mut self.urgent) {
            if self.connected && self.views.contains_key(&pos) {
                self.fetch_chunk(pos, false).await;
            }
        }
    }
}
