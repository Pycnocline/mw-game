//! 机器动静的查询。主线程给一份名单就问一次，单独一个任务，不排在区块和背包后面。
use super::vehicles::Watching;
use super::{SessionEvent, Worker};
use tokio::sync::watch;

impl Worker {
    pub(super) fn watch_motions(&self, mut ask: watch::Receiver<Vec<[i32; 3]>>) -> Watching {
        let client = self.client.motions();
        let (mode, events) = (self.cfg.mode, self.event_tx.clone());
        Watching::new(tokio::spawn(async move {
            while ask.changed().await.is_ok() {
                let cells = ask.borrow_and_update().clone();
                // 出错就等下一份名单；掉线由别的请求发现，这里不管重连。
                let Ok(motions) = client.fetch(mode, &cells).await else {
                    continue;
                };
                let told = cells.into_iter().zip(motions).collect();
                if events.send(SessionEvent::Motions(told)).is_err() {
                    return;
                }
            }
        }))
    }
}
