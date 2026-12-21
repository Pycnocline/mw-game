//! 离线预演快照的排队：网关线程提出请求并等待，权威线程拍好后交回字节。

use std::sync::mpsc::{channel, Sender};
use std::sync::Mutex;
use std::time::Duration;

/// 网关线程等快照的上限。
const WAIT: Duration = Duration::from_secs(5);
/// 同时排队的上限。
const MAX_QUEUE: usize = 4;

/// 一次快照请求。
pub struct SnapshotJob {
    /// 以谁的身份拍，只给这名玩家有权看的工厂。
    pub player: u64,
    /// 结果；错误是给网页的简短原因。
    pub reply: Sender<Result<Vec<u8>, String>>,
}

/// 网关线程与权威线程之间的快照队列。
#[derive(Default)]
pub struct Snapshots {
    queue: Mutex<Vec<SnapshotJob>>,
}

impl Snapshots {
    /// 权威线程取走全部请求。
    pub fn take(&self) -> Vec<SnapshotJob> {
        self.queue
            .lock()
            .map(|mut q| std::mem::take(&mut *q))
            .unwrap_or_default()
    }

    /// 网关线程请求一份快照并等结果。
    pub(super) fn request(&self, player: u64) -> Result<Vec<u8>, String> {
        let (reply, wait) = channel();
        {
            let mut q = self.queue.lock().map_err(|_| "unavailable")?;
            if q.len() >= MAX_QUEUE {
                return Err("busy".to_owned());
            }
            q.push(SnapshotJob { player, reply });
        }
        wait.recv_timeout(WAIT)
            .unwrap_or_else(|_| Err("timeout".to_owned()))
    }
}
