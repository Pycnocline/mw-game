//! 光影档位、渲染比例与超分。
//!
//! 光影档位：开局按设置或启动参数选，游戏里改设置当场换。启用不了时临时用低一档
//! （最高、高、低、标准）并提示；保存的档位不改，下次启动照原样再试。

use super::Play;
use crate::voxel_view as view;
use mw_graphics::{voxel::pack::Tier, Quality, Renderer, UpscaleMethod};
use mw_play::VoxelGame;
use mw_ui::settings::{self, Settings, ShaderTier};

/// 设置里最近一次应用过的光影选择。`--low` 和 `--high` 只管开局，不改设置，
/// 所以要记住设置本身的值，改别的选项时才不会把它换掉。
pub(super) struct Shaders {
    setting: ShaderTier,
    /// 开局时想用的档位没能启用，实际用的是这一档，还没告诉玩家。
    settled: Option<ShaderTier>,
    /// 最高档在多少像素的窗口下确认过显存够用。
    roomy: u64,
    /// 已经提示过超分用不了，重新打开超分前不再提示。
    warned: bool,
    /// 已经提示过所选的超分方式用不了。
    refusal_shown: bool,
    /// 这次运行里超分用不了，“自动”比例不再降，否则只剩发糊的普通放大。
    unavailable: bool,
    /// “自动”渲染比例的判断。
    auto: super::auto_scale::AutoScale,
}

/// 设置里的档位对应哪一档着色器。
fn tier(setting: ShaderTier) -> Tier {
    match setting {
        ShaderTier::Standard => Tier::Baseline,
        ShaderTier::Low => Tier::Low,
        ShaderTier::High => Tier::High,
        ShaderTier::Top => Tier::Top,
    }
}

pub(super) fn report(e: &str) {
    crate::diag::log(mw_telemetry::Level::Error, "voxel_app", e);
    eprintln!("{e}");
}

/// `want` 启用不了时依次退到哪几档；标准档兜底。
fn steps(want: ShaderTier) -> &'static [ShaderTier] {
    use ShaderTier::{High, Low, Standard, Top};
    match want {
        Top => &[Top, High, Low, Standard],
        High => &[High, Low, Standard],
        Low => &[Low, Standard],
        Standard => &[Standard],
    }
}

/// 换到 `want`，不行就一档档往下退。返回实际用上的。`room` 查最高档的显存够不够。
fn settle(
    gpu: &mut Renderer,
    want: ShaderTier,
    room: impl Fn(&Renderer) -> Result<(), String>,
) -> ShaderTier {
    for &step in steps(want) {
        let fits = match step {
            ShaderTier::Top => room(gpu),
            _ => Ok(()),
        };
        match fits.and_then(|()| view::set_shaders(gpu, tier(step))) {
            Ok(()) => return step,
            Err(e) => report(&e),
        }
    }
    ShaderTier::Standard
}

/// 渲染器的着色器档位在设置里叫什么。
fn named(tier: Tier) -> ShaderTier {
    match tier {
        Tier::Baseline => ShaderTier::Standard,
        Tier::Low => ShaderTier::Low,
        Tier::High => ShaderTier::High,
        Tier::Top => ShaderTier::Top,
    }
}

/// 设置里的超分方式对应渲染器的哪种算法。
pub(super) fn method(settings: &Settings) -> UpscaleMethod {
    match settings.upscale.method() {
        settings::UpscaleMethod::General => UpscaleMethod::General,
        settings::UpscaleMethod::Own => UpscaleMethod::Own,
        settings::UpscaleMethod::XessSr => UpscaleMethod::XessSr,
    }
}

impl Shaders {
    /// 打开体素渲染器。想用的档位不可用时渲染器自己会用标准档。
    pub(super) fn start(
        gpu: &mut Renderer,
        game: &VoxelGame,
        forced: Tier,
        setting: ShaderTier,
    ) -> Result<Self, String> {
        let mut want = if forced == Tier::Baseline {
            tier(setting)
        } else {
            forced
        };
        let asked = want;
        // 先看显存再建，建到一半才发现不够就来不及退了。
        let room = match want {
            Tier::Top => gpu.room_for_top(),
            _ => Ok(()),
        };
        if let Err(e) = room {
            report(&e);
            want = Tier::High;
        }
        for line in view::enable(gpu, &game.tile_blocks(), &game.tile_names(), want)? {
            eprintln!("{line}");
        }
        if let Some(e) = gpu.voxels().and_then(|(v, _)| v.fallback()) {
            report(e);
        }
        crate::top_effects::reset(gpu);
        #[cfg(feature = "lab")]
        crate::lab::apply(gpu, game);
        let mut got = gpu.voxels().map_or(Tier::Baseline, |(v, _)| v.tier());
        // 渲染器自己只会退到标准档，这里从想用的下一档开始再试。
        if got != want {
            let next = steps(named(want)).get(1).copied();
            if let Some(next) = next {
                got = tier(settle(gpu, next, Renderer::room_for_top));
            }
        }
        let settled = (got != asked).then(|| named(got));
        Ok(Self {
            setting,
            settled,
            roomy: 0,
            auto: Default::default(),
            warned: false,
            refusal_shown: false,
            unavailable: false,
        })
    }
}

impl Play {
    /// 设置里的光影改了就当场换，世界不重新加载。
    pub(super) fn apply_shaders(&mut self) {
        let want = self.vui.ui.ui.settings.shaders;
        let mut settled = self.shaders.settled.take();
        if want != self.shaders.setting {
            settled = Some(settle(&mut self.gpu, want, Renderer::room_for_top))
                .filter(|got| *got != want);
            self.shaders.setting = want;
        }
        if let Some(got) = settled {
            self.tell_fallback(got);
        }
    }

    /// 想用的档位没能启用，告诉玩家暂时用的是 `got`。保存的设置不动。
    fn tell_fallback(&mut self, got: ShaderTier) {
        self.set_notice(mw_ui::i18n::tr(match got {
            ShaderTier::High => "desk.shaders.top_failed",
            ShaderTier::Low => "desk.shaders.failed_low",
            _ => "desk.shaders.failed",
        }));
    }

    /// 窗口变大后最高档要更多显存，不够时退回高档。每个尺寸只查一次，
    /// 缩回去不用再查。
    pub(super) fn recheck_room(&mut self) {
        let [w, h]: [u32; 2] = self.window.inner_size().into();
        let pixels = u64::from(w) * u64::from(h);
        let top = self
            .gpu
            .voxels()
            .is_some_and(|(v, _)| v.tier() == Tier::Top);
        if !top || pixels <= self.shaders.roomy {
            return;
        }
        if let Err(e) = self.gpu.room_for_top() {
            report(&e);
            let got = settle(&mut self.gpu, ShaderTier::High, Renderer::room_for_top);
            if self.shaders.setting == ShaderTier::Top {
                self.tell_fallback(got);
            }
            return;
        }
        self.shaders.roomy = pixels;
    }

    /// 按过 F3+J 后写明全局光照现在开没开。
    pub(super) fn tell_light_flip(&mut self) {
        let setting = self.vui.ui.ui.settings.global_light;
        if let Some(key) = crate::global_light::take_notice(&mut self.gpu, setting) {
            self.set_notice(mw_ui::i18n::tr(key));
        }
    }

    /// 光晕、渲染比例和超分交给渲染器。需要的管线在后台编译，编好前先用普通放大。
    pub(super) fn apply_quality(&mut self) {
        if let Err(e) = self.gpu.set_glow(self.vui.ui.ui.settings.glow) {
            crate::diag::log(mw_telemetry::Level::Error, "voxel_app", &e);
            self.vui.ui.ui.settings.glow = false;
            self.set_notice(mw_ui::i18n::tr("desk.glow.failed"));
        }
        let traced = self.vui.ui.ui.settings.global_light;
        crate::global_light::set(traced.then(Default::default));
        self.gpu
            .set_depth_blur(match self.vui.ui.ui.settings.depth_blur {
                true => mw_graphics::DepthBlur::Background,
                false => mw_graphics::DepthBlur::Off,
            });
        // 按实际启用的档位算，启动参数指定的也算在内。
        let tier = self.gpu.voxels().map_or(Tier::Baseline, |(v, _)| v.tier());
        let size = self.window.inner_size().into();
        let s = &mut self.vui.ui.ui.settings;
        s.upscale.auto_scale = (self.shaders.auto).choose(size, tier, !self.shaders.unavailable);
        // 最高档没有多重采样，玩家没选过时替他打开时域抗锯齿。
        s.upscale.needs_smoothing = tier == Tier::Top;
        let u = s.upscale;
        // 插帧要用超分的运动信息，测试时临时打开插帧也要它。
        let temporal = u.temporal() || self.wants_generation();
        self.shaders.warned &= u.temporal();
        self.gpu.set_quality(Quality {
            scale: f32::from(u.scale()) / 100.,
            temporal,
            sharpness: u.sharpness,
            method: method(&self.vui.ui.ui.settings),
        });
        self.apply_generation();
    }

    /// 每帧看一眼超分有没有启用失败。只在玩家自己打开时提示，且只提示一次；
    /// 设置保留，换台电脑或驱动后仍可用。
    pub(super) fn watch_quality(&mut self) {
        let settings = &self.vui.ui.ui.settings;
        let asked = settings.upscale.temporal == Some(true);
        let automatic = settings.upscale.scale.is_none();
        if automatic && !self.shaders.unavailable && self.gpu.render_size().1.is_some() {
            self.shaders.unavailable = true;
            self.apply_quality();
            return;
        }
        // 玩家自己选了比例时的耗时说明不了原生分辨率有多慢。
        let slow = |ms| automatic && self.shaders.auto.observe(ms);
        if self.gpu.gpu_ms().is_some_and(slow) {
            self.apply_quality();
            return;
        }
        let vendor = method(settings) == UpscaleMethod::XessSr;
        if vendor && !self.shaders.refusal_shown && self.gpu.upscale_refused().is_some() {
            self.shaders.refusal_shown = true;
            self.set_notice(mw_ui::i18n::tr("desk.upscale.xess_unavailable"));
        }
        if !asked || self.shaders.warned || self.gpu.render_size().1.is_none() {
            return;
        }
        self.shaders.warned = true;
        self.set_notice(mw_ui::i18n::tr("desk.upscale.unavailable"));
    }

    /// F3 里的一行：场景实际绘制的尺寸，以及超分是否真的在用。
    pub(super) fn resolution_line(&self) -> String {
        let ([w, h], problem) = self.gpu.render_size();
        let used = self.gpu.upscale_method();
        let state = if used == Some(UpscaleMethod::XessSr) {
            "xess"
        } else if used == Some(UpscaleMethod::Own) {
            "own"
        } else if self.gpu.upscaling() {
            "on"
        } else if problem.is_some() {
            "failed"
        } else if self.vui.ui.ui.settings.upscale.temporal() {
            "waiting"
        } else {
            "off"
        };
        mw_ui::i18n::tr_args(
            "desk.hud.dbg_scene",
            &[
                ("w", &w.to_string()),
                ("h", &h.to_string()),
                ("up", &mw_ui::i18n::tr(&format!("desk.hud.upscale.{state}"))),
            ],
        )
    }
}

#[cfg(test)]
mod tests;
