//! 加载流程协调状态机：防重复启动、过期结果丢弃、分步推进与新建半成品目录清理决策。
//!
//! 本模块不依赖窗口或 GPU，可在单元测试中直接驱动并验证全部状态迁移。

use mw_ui::loading_screen::{LoadingKind, LoadingPhase, LoadingState};
use std::path::{Path, PathBuf};

/// 窗口线程在后台准备完毕后的分步阶段。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LoadStep {
    /// 尚未画完首帧 loading 画面，禁止启动耗时任务。
    WaitingFirstFrame,
    /// 后台任务正在扫描、校验、建档或装配世界。
    BackgroundWork,
    /// 窗口线程：准备音频设备与音效。
    PrepareAudio,
    /// 窗口线程：准备着色器与图形资源。
    PrepareShaders,
    /// 窗口线程：分帧推进区块流并等待出生点/读档位置附近就绪。
    PrepareChunks,
    /// 已全部就绪，可交还控制权。
    Ready,
    /// 已失败或已取消。
    Done,
}

/// 单次加载请求的归属与清理信息。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct JobMeta {
    pub id: u64,
    pub kind: LoadingKind,
    /// 仅当本次是新建世界且启动前该目录尚不存在时记录。
    pub created_dir: Option<PathBuf>,
}

/// 加载协调器：维护唯一活动 `job_id`、防连点锁、进度状态与待清理目录。
#[derive(Clone, Debug)]
pub struct LoadingCoordinator {
    next_id: u64,
    active: Option<JobMeta>,
    pub step: LoadStep,
    pub ui: LoadingState,
}

impl Default for LoadingCoordinator {
    fn default() -> Self {
        Self::new()
    }
}

impl LoadingCoordinator {
    pub fn new() -> Self {
        Self {
            next_id: 1,
            active: None,
            step: LoadStep::Done,
            ui: LoadingState::new(LoadingKind::Load, LoadingPhase::ScanSaves),
        }
    }

    /// 尝试受理一次进入请求。已有活动加载任务时返回 `None`（防连点/重复开局）。
    pub fn begin(&mut self, kind: LoadingKind, initial_phase: LoadingPhase) -> Option<u64> {
        if self.active.is_some() {
            return None;
        }
        let id = self.next_id;
        self.next_id = self.next_id.saturating_add(1);
        self.active = Some(JobMeta {
            id,
            kind,
            created_dir: None,
        });
        self.step = LoadStep::WaitingFirstFrame;
        self.ui = LoadingState::new(kind, initial_phase);
        Some(id)
    }

    /// 当前活动任务编号。
    pub fn active_id(&self) -> Option<u64> {
        self.active.as_ref().map(|m| m.id)
    }

    /// 判断消息是否属于当前活动任务；过期或已取消任务的返回结果一律丢弃。
    pub fn is_current(&self, job_id: u64) -> bool {
        self.active.as_ref().is_some_and(|m| m.id == job_id)
    }

    /// 首帧 loading 画面绘制完成后，推进到后台工作阶段。返回 `true` 表示此时应启动后台任务。
    pub fn mark_first_frame_drawn(&mut self) -> bool {
        if self.step == LoadStep::WaitingFirstFrame && self.active.is_some() {
            self.step = LoadStep::BackgroundWork;
            return true;
        }
        false
    }

    /// 记录本次新建且原本不存在的世界目录；仅匹配当前任务时生效。
    pub fn record_created_dir(&mut self, job_id: u64, dir: PathBuf) {
        if let Some(meta) = self.active.as_mut().filter(|m| m.id == job_id) {
            if meta.kind == LoadingKind::Create {
                meta.created_dir = Some(dir);
            }
        }
    }

    /// 更新阶段（忽略过期任务）。
    pub fn on_phase(&mut self, job_id: u64, phase: LoadingPhase) -> bool {
        if !self.is_current(job_id) {
            return false;
        }
        self.ui.set_phase(phase);
        true
    }

    /// 展示继续游戏重试提示（忽略过期任务）。
    pub fn on_detail(&mut self, job_id: u64, detail: Option<String>) -> bool {
        if !self.is_current(job_id) {
            return false;
        }
        self.ui.detail = detail;
        true
    }

    /// 后台装配完成（忽略过期任务），进入窗口线程音频准备阶段。
    pub fn on_prepared(&mut self, job_id: u64) -> bool {
        if !self.is_current(job_id) || self.step != LoadStep::BackgroundWork {
            return false;
        }
        self.step = LoadStep::PrepareAudio;
        self.ui.set_phase(LoadingPhase::PrepareAudio);
        true
    }

    /// 推进到下一窗口线程步骤。
    pub fn advance_step(&mut self, next: LoadStep, phase: LoadingPhase) {
        self.step = next;
        self.ui.set_phase(phase);
    }

    /// 更新附近区块准备进度（单调且未就绪前不超过 99%）。
    pub fn on_chunk_progress(&mut self, done: usize, total: usize) {
        self.step = LoadStep::PrepareChunks;
        self.ui.set_phase(LoadingPhase::PrepareChunks);
        self.ui.set_progress(done, total);
    }

    /// 标记成功就绪，解除新建目录的清理责任。
    pub fn finish_ready(&mut self, job_id: u64) -> bool {
        if !self.is_current(job_id) {
            return false;
        }
        self.active = None;
        self.step = LoadStep::Ready;
        true
    }

    /// 取消或失败当前任务，返回应清理的新建未完成目录（若有）。
    /// 已有存档的 `created_dir` 始终为 `None`，绝不会被清理。
    pub fn abort(&mut self) -> Option<PathBuf> {
        self.step = LoadStep::Done;
        self.active.take().and_then(|m| m.created_dir)
    }

    /// 若 `job_id` 仍是当前任务则终止它，返回待清理目录。
    pub fn fail(&mut self, job_id: u64) -> Option<PathBuf> {
        if !self.is_current(job_id) {
            return None;
        }
        self.abort()
    }
}

/// 若路径存在且确实是本次新建的未完成目录，则安全删除。
pub fn remove_incomplete_dir(dir: Option<&Path>) {
    if let Some(path) = dir {
        if path.exists() {
            let _ = std::fs::remove_dir_all(path);
        }
    }
}

/// RAII 保护：仅在新建世界目录尚未交接给窗口线程且任务失败/取消时清理半成品。
pub(super) struct NewDirGuard {
    dir: Option<PathBuf>,
    shared: std::sync::Arc<std::sync::Mutex<Option<PathBuf>>>,
}

impl NewDirGuard {
    pub(super) fn new(shared: std::sync::Arc<std::sync::Mutex<Option<PathBuf>>>) -> Self {
        Self { dir: None, shared }
    }

    pub(super) fn arm(&mut self, dir: PathBuf) {
        if let Ok(mut slot) = self.shared.lock() {
            *slot = Some(dir.clone());
        }
        self.dir = Some(dir);
    }

    pub(super) fn disarm(&mut self) -> Option<PathBuf> {
        self.dir.take()
    }
}

impl Drop for NewDirGuard {
    fn drop(&mut self) {
        if let Some(dir) = self.dir.take() {
            remove_incomplete_dir(Some(&dir));
            if let Ok(mut slot) = self.shared.lock() {
                *slot = None;
            }
        }
    }
}
