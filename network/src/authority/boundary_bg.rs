//! 后台存档：状态在模拟线程上取，写盘在单独的线程上做，期间世界照常推进。
//!
//! 同一时刻至多一个。写完后写盘线程往控制队列投一条 [`SimRequest::SaveWritten`]，
//! 由模拟线程登记结果；同步存档、备份和停服先等它写完。

use super::boundary::{self, Marks};
use super::queue::Queue;
use super::state::{AuthorityState, SimRequest};
use anyhow::{anyhow, Result};
use std::path::PathBuf;
use std::sync::{mpsc, Arc};
use std::thread::JoinHandle;

/// 写完后的结果从这里收到。
pub(super) type Outcome = mpsc::Receiver<Result<()>>;

/// 正在写盘的那一次存档。
#[derive(Default)]
pub(super) struct Saving {
    serial: u64,
    pending: Option<Pending>,
}

struct Pending {
    serial: u64,
    writer: JoinHandle<Result<()>>,
    marks: Marks,
    done: mpsc::Sender<Result<()>>,
}

/// 发起后台存档的请求。
pub(super) struct Request {
    pub(super) dir: PathBuf,
    pub(super) queue: Arc<Queue>,
    pub(super) reply: mpsc::Sender<Result<Option<Outcome>>>,
}

impl Request {
    pub(super) fn respond(self, st: &mut AuthorityState) {
        let _ = self.reply.send(start(st, self.dir, self.queue));
    }
}

/// 上一次还没写完，或者还有世界通知没送达，就什么都不做，返回 `None`。
fn start(st: &mut AuthorityState, dir: PathBuf, queue: Arc<Queue>) -> Result<Option<Outcome>> {
    if st.saving.pending.is_some() || boundary::awaiting(st) {
        return Ok(None);
    }
    let (batch, marks) = boundary::stage(st, &dir)?;
    st.saving.serial += 1;
    let serial = st.saving.serial;
    let spawned = std::thread::Builder::new()
        .name("mw-save".into())
        .spawn(move || {
            let res = batch.write();
            queue.control(SimRequest::SaveWritten(serial));
            res
        });
    let writer = match spawned {
        Ok(writer) => writer,
        Err(e) => {
            return boundary::settle(st, marks, Err(anyhow!("save thread: {e}"))).map(|()| None)
        }
    };
    let (done, outcome) = mpsc::channel();
    st.saving.pending = Some(Pending {
        serial,
        writer,
        marks,
        done,
    });
    Ok(Some(outcome))
}

/// 第 `serial` 次写完了。已经被 [`finish`] 收走的不再管。
pub(super) fn written(st: &mut AuthorityState, serial: u64) {
    if (st.saving.pending.as_ref()).is_some_and(|p| p.serial == serial) {
        finish(st);
    }
}

/// 有正在写的就等它写完并登记结果。
pub(super) fn finish(st: &mut AuthorityState) {
    let Some(p) = st.saving.pending.take() else {
        return;
    };
    let res = p
        .writer
        .join()
        .unwrap_or_else(|_| Err(anyhow!("save thread panicked")));
    let _ = p.done.send(boundary::settle(st, p.marks, res));
}

#[cfg(test)]
mod tests;
