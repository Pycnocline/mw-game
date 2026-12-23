//! 存档、备份、暂停与停服。

use super::super::boundary_bg;
use super::super::state::SimRequest;
use super::AuthorityService;
use anyhow::{Context, Result};
use std::path::Path;
use std::sync::{mpsc, Arc};

impl AuthorityService {
    /// 在安全边界将脏区块写入区域文件并调用 `World::save_at_boundary` 持久化系统域与回执账本。
    ///
    /// 有世界通知还没送达时先推进一两拍再存。
    pub fn save_at_boundary(&self, dir: &Path) -> Result<()> {
        let (reply, rx) = mpsc::channel();
        self.control(SimRequest::Save(dir.to_path_buf(), reply))?;
        rx.recv().context("authority stopped")?
    }

    /// 运行中备份到 `dir/backups/b.<stamp>`，返回备份名。`keep` 为 0 时不裁剪旧备份。
    ///
    /// `dir` 必须是本服务打开的世界。拷贝占用模拟线程，期间不推进世界。
    pub fn backup(&self, dir: &Path, stamp: u64, keep: usize) -> Result<String> {
        let (reply, rx) = mpsc::channel();
        self.control(SimRequest::Backup(dir.to_path_buf(), stamp, keep, reply))?;
        rx.recv().context("authority stopped")?
    }

    /// 发起一次后台存档：状态在模拟线程上取，写盘在另一个线程上做，期间照常推进。
    ///
    /// 上一次还没写完，或者有世界通知还没送达时不发起，返回 `None`，过一拍再试。写完后从返回的通道收到结果；失败时盘上仍是
    /// 上一次的存档，没写成的内容留到下一次。
    pub fn save_behind(&self, dir: &Path) -> Result<Option<mpsc::Receiver<Result<()>>>> {
        let (reply, rx) = mpsc::channel();
        self.control(SimRequest::SaveBehind(boundary_bg::Request {
            dir: dir.to_path_buf(),
            queue: Arc::clone(&self.queue),
            reply,
        }))?;
        rx.recv().context("authority stopped")?
    }

    /// 停住或继续按真实时间算的规则（在场租约、限速窗口）。
    ///
    /// 世界推进由宿主调用 [`Self::tick`] 决定，暂停时宿主自己不要再调；请求照常受理。
    pub fn set_paused(&self, paused: bool) {
        self.started.set_paused(paused);
    }

    /// 是否正在暂停。
    pub fn is_paused(&self) -> bool {
        self.started.is_paused()
    }

    /// 停服：不再接收请求，等模拟线程做完已收下的和没写完的存档后退出。不另外存档。
    pub fn close(&self) {
        self.queue.close();
        let thread = self.thread.lock().unwrap_or_else(|e| e.into_inner()).take();
        if let Some(thread) = thread {
            if thread.join().is_err() {
                eprintln!("mw-network: authority thread panicked");
            }
        }
    }
}
