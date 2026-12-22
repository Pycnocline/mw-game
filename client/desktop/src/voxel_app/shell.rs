//! 窗口外壳：创建窗口和渲染器，在标题界面与游戏局之间切换。

use super::{title::TitleScene, Play};
use mw_graphics::Renderer;
use std::{path::PathBuf, sync::Arc};
use winit::{
    application::ApplicationHandler,
    dpi::LogicalSize,
    event::{DeviceEvent, DeviceId, WindowEvent},
    event_loop::{ActiveEventLoop, EventLoop},
    window::{Window, WindowId},
};

/// 标题和游戏局共用的窗口、界面输入状态和渲染器，切换界面时整体移交。
pub struct Shell {
    pub window: Arc<Window>,
    pub gui: egui_winit::State,
    pub gpu: Renderer,
}

impl Shell {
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
        let method = super::shaders::method(&crate::storage::load_settings().0);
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
        window.request_redraw();
        Ok(Self { window, gui, gpu })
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
        /// 新建时选了废城探险固定地图。已有存档按存档里钉选的预设打开。
        expedition: bool,
    },
    Continue {
        candidates: Vec<PathBuf>,
        skipped_notice: Option<String>,
    },
    Remote(mw_net::RemoteConfig),
}

/// 新世界的种子：环境变量 `MW_SEED`，否则取当前时间打散成完整的 64 位。
pub fn fresh_seed() -> i64 {
    std::env::var("MW_SEED")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or_else(|| {
            let nanos = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(2026, |d| d.as_nanos() as u64);
            scramble(nanos) as i64
        })
}

/// 把时间戳打散成均匀的 64 位（splitmix64 的终结步），相邻时刻得到差别很大的种子。
fn scramble(mut z: u64) -> u64 {
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

/// 新建页输入的种子文字：留空随机，数字按整数，其他文字取哈希；数字超出 64 位范围返回 `None`。
pub fn seed_from_input(text: &str) -> Option<i64> {
    if text.trim().is_empty() {
        Some(fresh_seed())
    } else {
        mw_play::seed_from_text(text)
    }
}

enum Scene {
    Title(Box<TitleScene>),
    Play(Box<Play>),
}

struct App {
    scene: Option<Scene>,
    error: Option<String>,
    compat: bool,
    tier: mw_graphics::voxel::pack::Tier,
}

impl App {
    fn fail(&mut self, events: &ActiveEventLoop, e: String) {
        self.error = Some(e);
        events.exit();
    }

    fn back_to_title(&mut self, events: &ActiveEventLoop, shell: Shell, notice: String) {
        crate::diag::log(mw_telemetry::Level::Error, "voxel_app", &notice);
        eprintln!("{notice}");
        match TitleScene::new_with_notice(shell, Some(notice)) {
            Ok(t) => self.scene = Some(Scene::Title(Box::new(t))),
            Err(e) => self.fail(events, e),
        }
    }

    fn start(&mut self, events: &ActiveEventLoop, shell: Shell, launch: Launch) {
        match launch {
            Launch::Local {
                dir,
                seed,
                profile,
                packs,
                is_new,
                expedition,
            } => match Play::open(
                shell, dir, seed, profile, packs, self.tier, is_new, expedition,
            ) {
                Ok(play) => self.scene = Some(Scene::Play(Box::new(play))),
                Err((shell, err)) => self.back_to_title(events, shell, err),
            },
            Launch::Remote(cfg) => match Play::open_remote(shell, cfg, self.tier) {
                Ok(play) => self.scene = Some(Scene::Play(Box::new(play))),
                Err((shell, err)) => self.back_to_title(events, shell, err),
            },
            Launch::Continue {
                candidates,
                mut skipped_notice,
            } => {
                let mut cur_shell = shell;
                let mut failures: Vec<String> = Vec::new();
                for dir in candidates {
                    let name = dir.file_name().and_then(|n| n.to_str()).map_or_else(
                        || mw_ui::i18n::tr("desk.shell.save_fallback"),
                        str::to_owned,
                    );
                    match Play::open(
                        cur_shell,
                        Some(dir),
                        fresh_seed(),
                        mw_play::WorldProfile::stable(),
                        None,
                        self.tier,
                        false,
                        false,
                    ) {
                        Ok(mut play) => {
                            let mut notes = Vec::new();
                            if let Some(skip) = skipped_notice.take() {
                                notes.push(skip);
                            }
                            if !failures.is_empty() {
                                let sep = mw_ui::i18n::tr("desk.shell.list_sep");
                                let list = failures.join(&sep);
                                let msg = mw_ui::i18n::tr_args(
                                    "desk.shell.skipped_unopenable",
                                    &[("list", &list)],
                                );
                                crate::diag::log(mw_telemetry::Level::Warn, "voxel_app", &msg);
                                eprintln!("{msg}");
                                notes.push(msg);
                            }
                            for note in notes {
                                play.set_notice(note);
                            }
                            self.scene = Some(Scene::Play(Box::new(play)));
                            return;
                        }
                        Err((returned_shell, err)) => {
                            let msg = format!("{name}: {err}");
                            crate::diag::log(mw_telemetry::Level::Error, "voxel_app", &msg);
                            eprintln!("{msg}");
                            failures.push(msg);
                            cur_shell = returned_shell;
                        }
                    }
                }
                let mut summary = Vec::new();
                if let Some(skip) = skipped_notice {
                    summary.push(skip);
                }
                let sep = mw_ui::i18n::tr("desk.shell.list_sep");
                if !failures.is_empty() {
                    let list = failures.join(&sep);
                    summary.push(mw_ui::i18n::tr_args(
                        "desk.shell.no_continue_detail",
                        &[("list", &list)],
                    ));
                } else if summary.is_empty() {
                    summary.push(mw_ui::i18n::tr("desk.title.no_continue"));
                }
                self.back_to_title(events, cur_shell, summary.join(&sep));
            }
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
        }
    }

    fn window_event(&mut self, events: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        match self.scene.take() {
            Some(Scene::Play(mut play)) => match play.event(events, event) {
                Err(e) => self.fail(events, e),
                Ok(()) if play.leave => {
                    crate::diag::set_world_meta("none", false, Vec::new());
                    match TitleScene::new(play.into_shell()) {
                        Ok(t) => self.scene = Some(Scene::Title(Box::new(t))),
                        Err(e) => self.fail(events, e),
                    }
                }
                Ok(()) => self.scene = Some(Scene::Play(play)),
            },
            Some(Scene::Title(mut title)) => match title.event(events, event) {
                Err(e) => self.fail(events, e),
                Ok(Some(launch)) => self.start(events, title.into_shell(), launch),
                Ok(None) => self.scene = Some(Scene::Title(title)),
            },
            None => {}
        }
    }

    fn device_event(&mut self, _: &ActiveEventLoop, _: DeviceId, event: DeviceEvent) {
        if let (Some(Scene::Play(play)), DeviceEvent::MouseMotion { delta: (x, y) }) =
            (&mut self.scene, event)
        {
            if play.locked {
                play.mouse += glam::Vec2::new(x as f32, y as f32);
            }
        }
    }
}

pub fn run(compat: bool, tier: mw_graphics::voxel::pack::Tier) -> Result<(), String> {
    let mut app = App {
        scene: None,
        error: None,
        compat,
        tier,
    };
    let event_loop = EventLoop::new().map_err(|e| e.to_string())?;
    event_loop.run_app(&mut app).map_err(|e| e.to_string())?;
    if let Some(path) = crate::probe::finish() {
        eprintln!("诊断报告：{}", path.display());
    }
    app.error.map_or(Ok(()), Err)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typed_seeds_follow_the_documented_rules() {
        assert_eq!(seed_from_input("-17"), Some(-17));
        assert_eq!(seed_from_input("9223372036854775807"), Some(i64::MAX));
        assert_eq!(seed_from_input("9223372036854775808"), None);
        assert_eq!(seed_from_input("风车"), seed_from_input(" 风车 "));
        assert_ne!(seed_from_input("风车"), seed_from_input("磨坊"));
        assert!(seed_from_input("  ").is_some());
    }

    #[test]
    fn random_seeds_use_more_than_31_bits() {
        assert_ne!(scramble(1) >> 40, scramble(2) >> 40);
        let wide = (0u64..64).map(scramble).any(|s| s >> 31 != 0);
        assert!(wide);
    }
}
