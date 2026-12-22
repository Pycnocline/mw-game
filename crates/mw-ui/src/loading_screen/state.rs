//! 加载页纯状态：阶段、单调进度与连续动画时钟。

/// 加载页未达到“可操作”前允许展示的最大进度比例，避免提前显示 100%。
pub const MAX_LOADING_FRACTION: f32 = 0.99;

const INDETERMINATE_WIDTH: f32 = 0.28;
const INDETERMINATE_CYCLE_SECS: f32 = 1.6;
const SHEEN_CYCLE_SECS: f32 = 1.4;

/// 创建新世界还是加载已有世界。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LoadingKind {
    Create,
    Load,
}

impl LoadingKind {
    /// 对应本地化标题键。
    pub fn title_key(self) -> &'static str {
        match self {
            Self::Create => "ui.loading.creating",
            Self::Load => "ui.loading.loading",
        }
    }
}

/// 加载流程的当前阶段。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LoadingPhase {
    ScanSaves,
    ValidateSave,
    PrepareDir,
    LoadPacks,
    RegisterBlocks,
    LoadWorld,
    PrepareAudio,
    PrepareShaders,
    PrepareChunks,
    Finishing,
}

impl LoadingPhase {
    /// 返回当前阶段的本地化文本。`progress` 仅在有可靠总量时传入。
    pub fn label(self, progress: Option<(usize, usize)>) -> String {
        match (self, progress) {
            (Self::ScanSaves, _) => crate::i18n::tr("ui.loading.phase.scan"),
            (Self::ValidateSave, _) => crate::i18n::tr("ui.loading.phase.validate"),
            (Self::PrepareDir, _) => crate::i18n::tr("ui.loading.phase.dir"),
            (Self::LoadPacks, _) => crate::i18n::tr("ui.loading.phase.packs"),
            (Self::RegisterBlocks, _) => crate::i18n::tr("ui.loading.phase.registry"),
            (Self::LoadWorld, _) => crate::i18n::tr("ui.loading.phase.world"),
            (Self::PrepareAudio, _) => crate::i18n::tr("ui.loading.phase.audio"),
            (Self::PrepareShaders, _) => crate::i18n::tr("ui.loading.phase.shaders"),
            (Self::PrepareChunks, Some((done, total))) => crate::i18n::tr_args(
                "ui.loading.phase.chunks",
                &[("done", &done.to_string()), ("total", &total.to_string())],
            ),
            (Self::PrepareChunks, None) => crate::i18n::tr("ui.loading.phase.chunks_wait"),
            (Self::Finishing, _) => crate::i18n::tr("ui.loading.phase.finishing"),
        }
    }
}

/// 进度信息：未知总量时不编造百分比，有可靠总量时按完成量单调推进。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LoadingProgress {
    Indeterminate,
    Determinate { done: usize, total: usize },
}

/// 加载页纯状态：阶段、单调进度、连续动画时钟与可选提示。
#[derive(Clone, Debug, PartialEq)]
pub struct LoadingState {
    pub kind: LoadingKind,
    pub phase: LoadingPhase,
    pub progress: LoadingProgress,
    pub detail: Option<String>,
    anim_secs: f32,
    monotonic_fraction: f32,
}

impl LoadingState {
    pub fn new(kind: LoadingKind, phase: LoadingPhase) -> Self {
        Self {
            kind,
            phase,
            progress: LoadingProgress::Indeterminate,
            detail: None,
            anim_secs: 0.0,
            monotonic_fraction: 0.0,
        }
    }

    /// 切换阶段。阶段变化时重置单调进度。
    pub fn set_phase(&mut self, phase: LoadingPhase) {
        if self.phase != phase {
            self.phase = phase;
            self.progress = LoadingProgress::Indeterminate;
            self.monotonic_fraction = 0.0;
        }
    }

    /// 报告可靠完成量；同一阶段内只升不降，且未可操作前最高只到 [`MAX_LOADING_FRACTION`]。
    pub fn set_progress(&mut self, done: usize, total: usize) {
        if total == 0 {
            self.progress = LoadingProgress::Indeterminate;
            return;
        }
        let clamped_done = done.min(total);
        let raw = (clamped_done as f32 / total as f32).clamp(0.0, MAX_LOADING_FRACTION);
        let prev_less_or_eq = matches!(
            self.progress,
            LoadingProgress::Determinate {
                done: prev_done,
                total: prev_total,
            } if prev_total == total && clamped_done < prev_done
        );
        if raw >= self.monotonic_fraction && !prev_less_or_eq {
            self.monotonic_fraction = raw;
            self.progress = LoadingProgress::Determinate {
                done: clamped_done,
                total,
            };
        } else if matches!(self.progress, LoadingProgress::Indeterminate) {
            self.monotonic_fraction = self.monotonic_fraction.max(raw);
            self.progress = LoadingProgress::Determinate {
                done: clamped_done,
                total,
            };
        }
    }

    /// 切回不确定动画模式（不编造百分比）。
    pub fn set_indeterminate(&mut self) {
        self.progress = LoadingProgress::Indeterminate;
    }

    /// 推进动画时钟；即使没有新进度消息也持续更新。
    pub fn advance(&mut self, dt_secs: f32) {
        if dt_secs.is_finite() && dt_secs > 0.0 {
            self.anim_secs += dt_secs;
        }
    }

    pub fn anim_secs(&self) -> f32 {
        self.anim_secs
    }

    /// 当前可见的确定进度比例（0..=[`MAX_LOADING_FRACTION`]）；不确定模式返回 `None`。
    pub fn displayed_fraction(&self) -> Option<f32> {
        match self.progress {
            LoadingProgress::Indeterminate => None,
            LoadingProgress::Determinate { .. } => Some(self.monotonic_fraction),
        }
    }

    pub fn phase_text(&self) -> String {
        let pair = match self.progress {
            LoadingProgress::Indeterminate => None,
            LoadingProgress::Determinate { done, total } => Some((done, total)),
        };
        self.phase.label(pair)
    }

    /// 不确定进度条亮段的归一化位置 `(start, width)`，均在 `[0.0, 1.0]` 内。
    pub fn indeterminate_segment(&self) -> (f32, f32) {
        let travel = 1.0 - INDETERMINATE_WIDTH;
        let phase = (self.anim_secs / INDETERMINATE_CYCLE_SECS).rem_euclid(2.0);
        let t = if phase <= 1.0 { phase } else { 2.0 - phase };
        (t * travel, INDETERMINATE_WIDTH)
    }

    /// 确定进度条上扫光亮段的归一化起点。
    pub fn sheen_offset(&self) -> f32 {
        (self.anim_secs / SHEEN_CYCLE_SECS).rem_euclid(1.0)
    }
}
