//! 光影档位、渲染比例与超分。
//!
//! 光影档位：开局按设置或启动参数选，游戏里改设置当场换。启用不了时退回低一档
//! （最高、高、低、标准）并提示；若非启动参数临时指定，则同步写回设置以免下次启动重复失败。

mod status;

use super::Play;
use crate::voxel_view as view;
use mw_graphics::{voxel::pack::Tier, Quality, Renderer, UpscaleMethod};
use mw_play::VoxelGame;
use mw_ui::settings::{self, Settings, ShaderTier};

/// 设置里最近一次应用过的光影选择。`--low` 和 `--high` 只管开局，不改设置，
/// 所以要记住设置本身的值，改别的选项时才不会把它换掉。
pub(super) struct Shaders {
    setting: ShaderTier,
    /// 本次开局是否由命令行参数（`--low`/`--high`/`--top`）临时指定光影档位。
    forced: bool,
    /// 开局时想用的档位没能启用，实际用的是这一档，还没告诉玩家。
    settled: Option<ShaderTier>,
    /// 最高档在多少像素的窗口下确认过显存够用。
    roomy: u64,
    /// 已经提示过超分用不了，重新打开超分前不再提示。
    warned: bool,
    /// 已经提示过所选的超分方式用不了。
    refusal_shown: Option<UpscaleMethod>,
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
        settings::UpscaleMethod::Ai => UpscaleMethod::Ai,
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
            forced: forced != Tier::Baseline,
            settled,
            roomy: 0,
            auto: Default::default(),
            warned: false,
            refusal_shown: None,
            unavailable: false,
        })
    }

    /// 同步设置里的光影档位。返回 `(回退后的档位, 是否应写回 settings.json)`。
    fn sync_tier(
        &mut self,
        settings: &mut Settings,
        switch: impl FnOnce(ShaderTier) -> ShaderTier,
    ) -> (Option<ShaderTier>, bool) {
        if let Some(got) = self.settled.take() {
            if !self.forced {
                settings.shaders = got;
                self.setting = got;
                return (Some(got), true);
            }
            return (Some(got), false);
        }
        let want = settings.shaders;
        if want != self.setting {
            self.forced = false;
            let got = switch(want);
            if got != want {
                settings.shaders = got;
                self.setting = got;
                return (Some(got), true);
            }
            self.setting = want;
        }
        (None, false)
    }
}

impl Play {
    /// 设置里的光影改了就当场换，世界不重新加载。启用失败时同步写回可用档位。
    pub(super) fn apply_shaders(&mut self) {
        let gpu = &mut self.gpu;
        let (settled, persist) = self
            .shaders
            .sync_tier(&mut self.vui.ui.ui.settings, |want| {
                settle(gpu, want, Renderer::room_for_top)
            });
        if persist {
            self.save_settings_now();
        }
        if let Some(got) = settled {
            self.tell_fallback(got);
        }
    }

    /// 想用的档位没能启用，告诉玩家改用的是 `got`。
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
                if !self.shaders.forced {
                    self.vui.ui.ui.settings.shaders = got;
                    self.shaders.setting = got;
                    self.save_settings_now();
                }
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
        let glow = self.vui.ui.ui.settings.glow;
        #[cfg(feature = "lab")]
        let glow = crate::lab::upscale::glow(glow);
        if let Err(e) = self.gpu.set_glow(glow) {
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
        let quality = Quality {
            scale: f32::from(u.scale()) / 100.,
            temporal,
            sharpness: u.sharpness(),
            method: method(&self.vui.ui.ui.settings),
        };
        #[cfg(feature = "lab")]
        let quality = crate::lab::upscale::quality(quality);
        self.gpu.set_quality(quality);
        self.apply_generation();
    }
}

#[cfg(test)]
mod tests;
