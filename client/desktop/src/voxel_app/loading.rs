//! 世界创建与加载场景：统一接管新建、继续游戏与打开指定存档三个入口。
//!
//! 首帧先画出加载界面，再启动后台线程执行候选扫描、校验与世界装配；
//! 窗口线程仅分帧执行音频、着色器与附近区块预热，绝不同步阻塞等待后台任务。

mod poll;
mod state;
mod worker;

use super::{pacer::Pacer, shaders, shell::Shell, Play};
use crate::storage;
use glam::Vec3;
use mw_graphics::voxel::pack::Tier;
use mw_scene::scene::Frame;
use mw_ui::{
    loading_screen::{LoadingAction, LoadingKind, LoadingPhase, LoadingScreen},
    DrawList, Settings,
};
use mw_uipaint::{paint, FlatIcons, Translator};
use state::{LoadStep, LoadingCoordinator};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Receiver;
use std::sync::{Arc, Mutex};
use std::time::Instant;
use winit::{event::WindowEvent, event_loop::ActiveEventLoop};
pub(super) use worker::WorkerJob;
use worker::{spawn_worker, PreparedWorld, WorkerMsg};

/// 加载页前台动画帧率上限（失焦时由 `Pacer` 自动压到后台帧率）。
const LOADING_FPS: u32 = 60;
/// 动画时钟单步上限，避免系统休眠恢复后亮段瞬移。
const MAX_ANIM_DT_SECS: f32 = 0.1;

/// 退出加载场景时的结果。
pub(super) enum LoadingOutcome {
    Ready,
    Failed(String),
    Cancelled,
}

/// 标题页交接给加载场景的启动请求。
pub(super) struct LoadingRequest {
    pub job_id: u64,
    pub job: WorkerJob,
    pub tier: Tier,
}

pub struct LoadingScene {
    shell: Shell,
    screen: LoadingScreen,
    coord: LoadingCoordinator,
    settings: Settings,
    translator: Translator,
    points: (f32, f32),
    scale: f32,
    job_id: u64,
    pending_job: Option<WorkerJob>,
    rx: Option<Receiver<WorkerMsg>>,
    cancel: Arc<AtomicBool>,
    created_slot: Arc<Mutex<Option<PathBuf>>>,
    prepared: Option<PreparedWorld>,
    overlay: Option<crate::overlay::Overlay>,
    vui: Option<crate::voxel_ui::VoxelUi>,
    shaders: Option<shaders::Shaders>,
    tier: Tier,
    last_anim: Instant,
    aborted: bool,
}

impl LoadingScene {
    pub(super) fn new(shell: Shell, req: LoadingRequest) -> Self {
        let (settings, _) = storage::load_settings();
        storage::apply_locale(&settings.locale);
        let scale = crate::gameui::start_scale(settings.gui_scale);
        let (kind, phase) = match &req.job {
            WorkerJob::Create { .. } => (LoadingKind::Create, LoadingPhase::PrepareDir),
            WorkerJob::OpenWorld { .. } => (LoadingKind::Load, LoadingPhase::ValidateSave),
            WorkerJob::Continue => (LoadingKind::Load, LoadingPhase::ScanSaves),
            WorkerJob::ExistingLocal { .. } => (LoadingKind::Load, LoadingPhase::LoadPacks),
        };
        let mut coord = LoadingCoordinator::new();
        let _ = coord.begin(kind, phase);
        shell.window.set_cursor_visible(true);
        let _ = shell
            .window
            .set_cursor_grab(winit::window::CursorGrabMode::None);
        shell.window.request_redraw();
        Self {
            shell,
            screen: LoadingScreen::new(kind, phase),
            coord,
            settings,
            translator: Translator::new(scale),
            points: (0., 0.),
            scale,
            job_id: req.job_id,
            pending_job: Some(req.job),
            rx: None,
            cancel: Arc::new(AtomicBool::new(false)),
            created_slot: Arc::new(Mutex::new(None)),
            prepared: None,
            overlay: None,
            vui: None,
            shaders: None,
            tier: req.tier,
            last_anim: Instant::now(),
            aborted: false,
        }
    }

    pub(super) fn pacer(&mut self) -> (&mut Pacer, &winit::window::Window) {
        (&mut self.shell.pacer, &self.shell.window)
    }

    pub(super) fn shell_mut(&mut self) -> &mut Shell {
        &mut self.shell
    }

    pub(super) fn into_shell(self) -> Shell {
        self.shell
    }

    pub(super) fn cancel(&mut self) {
        if self.aborted {
            return;
        }
        self.aborted = true;
        self.cancel.store(true, Ordering::Release);
        self.pending_job = None;
        self.overlay = None;
        self.vui = None;
        self.shaders = None;
        // 若 `Prepared` 已到达窗口线程，先 drop `self.prepared`（内含 `NewDirGuard` 自动清理）；
        // 若 `Prepared` 仍在通道中或刚准备发送，丢弃 `self.rx` 后双方都由 `NewDirGuard::drop` 清理。
        let _ = self.rx.take();
        let _ = self.prepared.take();
        let _ = self.coord.abort();
    }

    pub(super) fn event(
        &mut self,
        events: &ActiveEventLoop,
        event: WindowEvent,
    ) -> Result<Option<LoadingOutcome>, String> {
        let _ = self.shell.gui.on_window_event(&self.shell.window, &event);
        match event {
            WindowEvent::Focused(focused) => self.shell.sfx.set_focused(focused),
            WindowEvent::CloseRequested => {
                self.cancel();
                events.exit();
            }
            WindowEvent::Resized(size) if size.width > 0 && size.height > 0 => {
                self.shell.gpu.resize(size.into());
            }
            WindowEvent::RedrawRequested => return self.draw(),
            _ => {}
        }
        Ok(None)
    }

    /// 消费已准备完毕的世界并转移 `Shell` 到 `Play`，重置局内计时。
    pub(super) fn finish_ready(mut self) -> Play {
        let mut p = self.prepared.take().expect("prepared world ready");
        let overlay = self.overlay.take().expect("overlay ready");
        let vui = self.vui.take().expect("vui ready");
        let shaders = self.shaders.take().expect("shaders ready");
        // 世界已达可操作状态，此时才解除新建目录的清理守卫。
        if let Some(mut guard) = p.created_guard.take() {
            let _ = guard.disarm();
        }
        if let Ok(mut slot) = self.created_slot.lock() {
            *slot = None;
        }
        let mut play = Play::assemble(
            self.shell,
            p.world,
            p.game,
            overlay,
            vui,
            shaders,
            p.radius_h,
            p.settings.thread_auto,
        );
        if let Some(hosted) = p.hosted {
            play.attach(hosted);
        }
        for note in p.notes {
            play.set_notice(note);
        }
        play
    }

    fn start_worker_if_waiting(&mut self) {
        if !self.coord.mark_first_frame_drawn() {
            return;
        }
        if let Some(job) = self.pending_job.take() {
            self.rx = Some(spawn_worker(
                self.job_id,
                job,
                self.cancel.clone(),
                self.created_slot.clone(),
            ));
        }
    }

    fn draw(&mut self) -> Result<Option<LoadingOutcome>, String> {
        let size = self.shell.window.inner_size();
        if self.shell.pacer.hidden() || size.width == 0 || size.height == 0 {
            return Ok(self.poll_background());
        }
        let now = Instant::now();
        let dt = now
            .saturating_duration_since(self.last_anim)
            .as_secs_f32()
            .min(MAX_ANIM_DT_SECS);
        self.last_anim = now;
        self.shell.sfx.tick_ui((dt * 1000.0) as u32);
        self.coord.ui.advance(dt);
        let first_frame = self.coord.step == LoadStep::WaitingFirstFrame;
        if !first_frame {
            if let Some(outcome) = self.poll_background() {
                return Ok(Some(outcome));
            }
        }
        self.screen.state = self.coord.ui.clone();
        let ctx = self.shell.gui.egui_ctx().clone();
        let raw = self.shell.gui.take_egui_input(&self.shell.window);
        let (mut cancel, mut list, mut scale) = (false, DrawList::default(), self.scale);
        let full = ctx.run_ui(raw, |root| {
            let c = root.ctx();
            let rect = c.content_rect();
            let points = (rect.width(), rect.height());
            scale = mw_ui::effective_scale(self.settings.gui_scale, points);
            if points != self.points || scale != self.scale {
                (self.points, self.scale) = (points, scale);
                self.translator.set_scale(scale);
            }
            let view = (points.0 / scale, points.1 / scale);
            let (input, time) = c.input(|i| (i.events.clone(), i.time));
            for ev in self.translator.translate(&input, time, false) {
                cancel |= self.screen.event(view, &ev) == Some(LoadingAction::Cancel);
            }
            self.shell.sfx.play_ui_sounds(self.screen.take_sounds());
            self.screen.draw(view, &self.settings, &mut list);
            let layer = egui::LayerId::new(egui::Order::Foreground, egui::Id::new("mw-loading"));
            paint(
                &c.layer_painter(layer),
                &list,
                scale,
                egui::Vec2::ZERO,
                &FlatIcons,
            );
        });
        if cancel {
            self.shell.gpu.apply_egui_textures(full.textures_delta);
            self.cancel();
            return Ok(Some(LoadingOutcome::Cancelled));
        }
        let frame = Frame {
            eye: Vec3::new(0., 10_000., 0.).into(),
            forward: Vec3::new(0., 0.9, 0.436),
            up: Vec3::Y,
            seconds: self.coord.ui.anim_secs(),
            landscape: &[],
            structures: &[],
            revision: 1,
            moving: &[],
            fov: 0.,
            far: 0.,
        };
        self.shell.gpu.time_of_day = 0.3;
        self.shell.gpu.draw(&frame, &ctx, full, None)?;
        if first_frame {
            self.start_worker_if_waiting();
        } else {
            self.shell.pacer.wait(LOADING_FPS);
        }
        self.shell.window.request_redraw();
        Ok(None)
    }
}

#[cfg(test)]
mod tests;
