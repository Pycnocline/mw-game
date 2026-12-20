//! 开档后低优先级后台区域文件校验巡检。
//!
//! 只校验开档时第 `N` 代不可变区域文件的长度与校验和，不持有 `DirStore` 锁，
//! 也不阻塞后续代号提交。巡检通过前由 [`GenStore`](super::GenStore) 钉住开档时的 `N` 与 `N-1`；
//! 若检出损坏则永久保持两代钉住并报告诊断。

use super::io::{DirIo, SaveIo};
use super::manifest::FileRef;
use crate::region::checksum;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};

/// 后台巡检当前状态。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PatrolState {
    /// 后台线程仍在校验中。
    Running,
    /// 全部区域文件校验通过。
    Passed,
    /// 检出损坏的区域文件诊断列表。
    Corrupt(Vec<String>),
}

/// 后台巡检句柄；离开作用域时自动请求取消并等待线程退出。
pub struct PatrolHandle {
    cancel: Arc<AtomicBool>,
    state: Arc<Mutex<PatrolState>>,
    thread: Option<JoinHandle<()>>,
    reported: bool,
}

fn verify_refs(dir: &Path, refs: &[FileRef], cancel: &AtomicBool) -> PatrolState {
    let io = match DirIo::open_readonly(dir) {
        Ok(io) => io,
        Err(e) => return PatrolState::Corrupt(vec![format!("巡检打开目录失败：{e}")]),
    };
    let mut errors = Vec::new();
    for f in refs {
        if cancel.load(Ordering::Relaxed) {
            return PatrolState::Running;
        }
        match io.len(&f.name) {
            Ok(Some(len)) if len == f.len => {}
            Ok(_) => {
                errors.push(format!("{}：巡检发现缺失或字节数不符", f.name));
                continue;
            }
            Err(e) => {
                errors.push(format!("{}：巡检读取长度失败：{e}", f.name));
                continue;
            }
        }
        match io.read(&f.name) {
            Ok(bytes) if checksum(&bytes) == f.sum => {}
            Ok(_) => errors.push(format!("{}：巡检发现校验不符", f.name)),
            Err(e) => errors.push(format!("{}：巡检读取失败：{e}", f.name)),
        }
    }
    if errors.is_empty() {
        PatrolState::Passed
    } else {
        PatrolState::Corrupt(errors)
    }
}

impl PatrolHandle {
    /// 为给定的区域文件引用列表启动 `"mw-save-patrol"` 后台巡检线程。
    pub fn spawn(dir: PathBuf, refs: Vec<FileRef>) -> Self {
        Self::spawn_gated(dir, refs, Arc::new(AtomicBool::new(true)))
    }

    /// 同 [`PatrolHandle::spawn`]，但线程要等 `gate` 变为 `true` 才开始校验（测试用，
    /// 用来固定“巡检未完成时连续存档”的时序）。
    #[doc(hidden)]
    pub fn spawn_gated(dir: PathBuf, refs: Vec<FileRef>, gate: Arc<AtomicBool>) -> Self {
        let cancel = Arc::new(AtomicBool::new(false));
        let state = Arc::new(Mutex::new(PatrolState::Running));
        let cancel_bg = Arc::clone(&cancel);
        let state_bg = Arc::clone(&state);
        let dir_bg = dir.clone();
        let refs_bg = refs.clone();
        let thread = thread::Builder::new()
            .name("mw-save-patrol".into())
            .spawn(move || {
                while !gate.load(Ordering::Acquire) && !cancel_bg.load(Ordering::Relaxed) {
                    thread::sleep(std::time::Duration::from_millis(1));
                }
                let result = verify_refs(&dir_bg, &refs_bg, &cancel_bg);
                if !cancel_bg.load(Ordering::Relaxed) {
                    if let Ok(mut guard) = state_bg.lock() {
                        *guard = result;
                    }
                }
            })
            .ok();
        if thread.is_none() {
            let fallback = verify_refs(&dir, &refs, &cancel);
            if let Ok(mut guard) = state.lock() {
                *guard = fallback;
            }
        }
        Self {
            cancel,
            state,
            thread,
            reported: false,
        }
    }

    /// 轮询巡检结果。若已报告过损坏则不再重复返回诊断，但保持 `Corrupt` 语义。
    pub fn poll(&mut self) -> Option<PatrolState> {
        let current = self.state.lock().ok()?.clone();
        match current {
            PatrolState::Running => None,
            PatrolState::Passed => {
                if let Some(t) = self.thread.take() {
                    let _ = t.join();
                }
                Some(PatrolState::Passed)
            }
            PatrolState::Corrupt(errs) => {
                if let Some(t) = self.thread.take() {
                    let _ = t.join();
                }
                if self.reported {
                    None
                } else {
                    self.reported = true;
                    Some(PatrolState::Corrupt(errs))
                }
            }
        }
    }
}

impl Drop for PatrolHandle {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Relaxed);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}
