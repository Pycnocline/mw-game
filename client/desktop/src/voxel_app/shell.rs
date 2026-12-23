//! 窗口外壳：创建窗口和渲染器，在标题界面与游戏局之间切换。

pub use super::seed::{fresh_seed, seed_from_input};
use super::{
    backdrop::TitleBackdrop, loading::LoadingScene, pacer::Pacer, perf::PerfScene,
    title::TitleScene, Play,
};
use mw_graphics::Renderer;
use std::{path::PathBuf, sync::Arc};
use winit::{
    application::ApplicationHandler,
    dpi::LogicalSize,
    event::{DeviceEvent, DeviceId, WindowEvent},
    event_loop::{ActiveEventLoop, EventLoop},
    window::{Window, WindowId},
};

/// 标题和游戏局共用的窗口、界面输入状态、音频与渲染器，切换界面时整体移交。
pub struct Shell {
    pub window: Arc<Window>,
    pub gui: egui_winit::State,
    pub gpu: Renderer,
    pub(super) pacer: Pacer,
    /// 共享音效宿主，让标题、加载、性能页与游玩局共用同一音频会话。
    pub(super) sfx: crate::sfx::Sfx,
    /// 最近一次退出世界时计算的安全背景视角；首次启动前为 `None`（纯天空默认视角）。
    pub(super) backdrop: Option<TitleBackdrop>,
}

impl Shell {
    pub(super) fn into_parts(self) -> (Arc<Window>, egui_winit::State, Renderer, Pacer) {
        (self.window, self.gui, self.gpu, self.pacer)
    }

    pub(super) fn into_parts_with_sfx(
        self,
    ) -> (
        Arc<Window>,
        egui_winit::State,
        Renderer,
        Pacer,
        crate::sfx::Sfx,
    ) {
        (self.window, self.gui, self.gpu, self.pacer, self.sfx)
    }

    fn open(events: &ActiveEventLoop, compat: bool) -> Result<Self, String> {
        Self::open_sized(events, compat, [1280., 800.])
    }

    pub(crate) fn open_sized(
        events: &ActiveEventLoop,
        compat: bool,
        size: [f64; 2],
    ) -> Result<Self, String> {
        let attrs = Window::default_attributes()
            .with_title(format!("mw-game {}", crate::build_tag()))
            .with_inner_size(LogicalSize::new(size[0], size[1]))
            .with_min_inner_size(LogicalSize::new(960., 600.));
        let window = Arc::new(events.create_window(attrs).map_err(|e| e.to_string())?);
        let dark = window.theme() == Some(winit::window::Theme::Dark);
        crate::storage::SYSTEM_DARK.store(dark, std::sync::atomic::Ordering::Relaxed);
        let settings = crate::storage::load_settings().0;
        let method = super::shaders::method(&settings);
        let gpu = Renderer::window(window.clone(), window.inner_size().into(), compat, method)?;
        crate::probe::attach_gpu(&gpu);
        let ctx = egui::Context::default();
        crate::storage::fonts(&ctx);
        let gui = egui_winit::State::new(
            ctx,
            egui::ViewportId::ROOT,
            &window,
            Some(window.scale_factor() as f32),
            window.theme(),
            None,
        );
        let mut sfx = crate::sfx::Sfx::open_with_device(
            crate::voxel_pack::pack_dir(),
            settings.output_device.as_deref(),
        );
        sfx.apply_settings(&settings);
        sfx.set_focused(window.has_focus());
        window.request_redraw();
        let pacer = Pacer::new();
        Ok(Self {
            window,
            gui,
            gpu,
            pacer,
            sfx,
            backdrop: None,
        })
    }
}

/// 要开的世界：本地存档目录与种子、继续游戏候选列表，或远程权威服务端配置。
pub enum Launch {
    Local {
        dir: Option<PathBuf>,
        seed: i64,
        profile: mw_play::WorldProfile,
        packs: Option<mw_ui::PackSelection>,
        is_new: bool,
        /// 新建时选的生成器预设（超平坦、废城探险固定地图），`None` 是普通地形。
        /// 已有存档按存档里钉选的预设打开。
        preset: Option<&'static str>,
    },
    OpenWorld {
        slug: String,
    },
    Continue,
    Remote(mw_net::RemoteConfig),
    /// 现搭一个功能试玩场景。
    Trial(&'static str),
    /// 性能测试页，不开世界。
    Perf,
}

pub(super) enum Scene {
    Title(Box<TitleScene>),
    Loading(Box<LoadingScene>),
    Play(Box<Play>),
    Perf(Box<PerfScene>),
}

pub(super) struct App {
    pub(super) scene: Option<Scene>,
    error: Option<String>,
    compat: bool,
    pub(super) tier: mw_graphics::voxel::pack::Tier,
    /// 系统收回了窗口（手机切到后台），见 `lifecycle.rs`。
    pub(super) asleep: bool,
    /// 代理控制的跨帧任务执行器。
    pub(super) agent: crate::agent::queue::TaskRunner,
    /// 全局单调递增的加载任务编号，保证过期结果被丢弃。
    pub(super) next_job_id: u64,
}

impl App {
    pub(super) fn fail(&mut self, events: &ActiveEventLoop, e: String) {
        self.error = Some(e);
        events.exit();
    }

    pub(super) fn back_to_title(&mut self, events: &ActiveEventLoop, shell: Shell, notice: String) {
        crate::diag::log(mw_telemetry::Level::Error, "voxel_app", &notice);
        eprintln!("{notice}");
        match TitleScene::new_with_notice(shell, Some(notice)) {
            Ok(t) => self.scene = Some(Scene::Title(Box::new(t))),
            Err(e) => self.fail(events, e),
        }
    }

    pub(super) fn show_title(&mut self, events: &ActiveEventLoop, shell: Shell) {
        match TitleScene::new(shell) {
            Ok(t) => self.scene = Some(Scene::Title(Box::new(t))),
            Err(e) => self.fail(events, e),
        }
    }

    fn start(&mut self, events: &ActiveEventLoop, shell: Shell, launch: Launch) {
        match launch {
            Launch::Perf => {
                self.scene = Some(Scene::Perf(Box::new(PerfScene::new(shell, self.compat))));
            }
            Launch::Local { .. } | Launch::OpenWorld { .. } | Launch::Continue => {
                self.start_loading_launch(shell, launch);
            }
            Launch::Trial(id) => self.start_trial(events, shell, id),
            Launch::Remote(cfg) => match Play::open_remote(shell, cfg, self.tier) {
                Ok(play) => self.scene = Some(Scene::Play(Box::new(play))),
                Err((shell, err)) => self.back_to_title(events, shell, err),
            },
        }
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, events: &ActiveEventLoop) {
        if self.scene.is_none() {
            match Shell::open(events, self.compat).and_then(TitleScene::new) {
                Ok(t) => self.scene = Some(Scene::Title(Box::new(t))),
                Err(e) => self.fail(events, e),
            }
        } else if let Err(e) = self.wake() {
            self.fail(events, e);
        }
    }

    fn suspended(&mut self, _: &ActiveEventLoop) {
        self.sleep();
    }

    fn about_to_wait(&mut self, events: &ActiveEventLoop) {
        self.idle(events);
    }

    fn window_event(&mut self, events: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        self.track_window(&event);
        if self.asleep && matches!(event, WindowEvent::RedrawRequested) {
            return;
        }
        if matches!(event, WindowEvent::RedrawRequested) {
            self.pump_agent(events);
        }
        match self.scene.take() {
            Some(Scene::Play(mut play)) => match play.event(events, event) {
                Err(e) => self.fail(events, e),
                Ok(()) if play.leave => {
                    self.agent
                        .cancel(&mw_ui::i18n::tr("desk.agent.left_to_menu"));
                    crate::diag::set_world_meta("none", false, Vec::new());
                    if play.perf {
                        self.start(events, play.into_shell(), Launch::Perf);
                    } else {
                        self.show_title(events, play.into_shell());
                    }
                }
                Ok(()) => self.scene = Some(Scene::Play(play)),
            },
            Some(Scene::Title(mut title)) => match title.event(events, event) {
                Err(e) => self.fail(events, e),
                Ok(Some(launch)) => self.start(events, title.into_shell(), launch),
                Ok(None) => self.scene = Some(Scene::Title(title)),
            },
            Some(Scene::Loading(mut loading)) => match loading.event(events, event) {
                Err(e) => {
                    loading.cancel();
                    self.back_to_title(events, loading.into_shell(), e);
                }
                Ok(Some(outcome)) => self.finish_loading(events, loading, outcome),
                Ok(None) => self.scene = Some(Scene::Loading(loading)),
            },
            Some(Scene::Perf(mut perf)) => match perf.event(events, event) {
                Err(e) => self.fail(events, e),
                Ok(true) => self.show_title(events, perf.into_shell()),
                Ok(false) => self.scene = Some(Scene::Perf(perf)),
            },
            None => {}
        }
    }

    fn device_event(&mut self, _: &ActiveEventLoop, _: DeviceId, event: DeviceEvent) {
        if let (Some(Scene::Play(play)), DeviceEvent::MouseMotion { delta: (x, y) }) =
            (&mut self.scene, event)
        {
            if play.locked && !play.cursor_state.take_drop_first_motion() {
                play.mouse += glam::Vec2::new(x as f32, y as f32);
            }
        }
    }
}

impl App {
    pub(super) fn pump_agent(&mut self, events: &ActiveEventLoop) {
        if !crate::agent::active() {
            return;
        }
        match &mut self.scene {
            Some(Scene::Play(play)) => play.pump_agent(events, &mut self.agent),
            Some(Scene::Title(title)) => crate::agent::dispatch::pump_non_play(
                "title",
                title.window(),
                events,
                &mut self.agent,
            ),
            Some(Scene::Perf(perf)) => crate::agent::dispatch::pump_non_play(
                "perf",
                perf.window(),
                events,
                &mut self.agent,
            ),
            Some(Scene::Loading(_)) | None => {}
        }
    }
}

pub fn run(
    windows: EventLoop<()>,
    compat: bool,
    tier: mw_graphics::voxel::pack::Tier,
) -> Result<(), String> {
    let mut app = App {
        scene: None,
        error: None,
        compat,
        tier,
        asleep: false,
        agent: Default::default(),
        next_job_id: 1,
    };
    windows.run_app(&mut app).map_err(|e| e.to_string())?;
    if let Some(path) = crate::probe::finish() {
        eprintln!("诊断报告：{}", path.display());
    }
    app.error.map_or(Ok(()), Err)
}
