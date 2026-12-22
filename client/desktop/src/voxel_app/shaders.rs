//! 光影档位、渲染比例与超分。
//!
//! 光影档位：开局按设置或启动参数选，游戏里改设置当场换。最高档显存不够时退回高档，
//! 其余的出错时退回标准档，都会提示。

use super::Play;
use crate::voxel_view as view;
use mw_graphics::{voxel::pack::Tier, Quality, Renderer, UpscaleMethod};
use mw_play::VoxelGame;
use mw_ui::settings::{self, Settings, ShaderTier};

/// 设置里最近一次应用过的光影选择。`--low` 和 `--high` 只管开局，不改设置，
/// 所以要记住设置本身的值，改别的选项时才不会把它换掉。
pub(super) struct Shaders {
    setting: ShaderTier,
    /// 开局时设置里的档位没能启用，实际用的是这一档。
    settled: Option<ShaderTier>,
    /// 最高档在多少像素的窗口下确认过显存够用。
    roomy: u64,
    /// 已经提示过超分用不了，重新打开超分前不再提示。
    warned: bool,
    /// 已经提示过所选的超分方式用不了。
    refusal_shown: bool,
    /// 这次运行里超分用不了，“自动”比例不再降，否则只剩发糊的普通放大。
    unavailable: bool,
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

fn report(e: &str) {
    crate::diag::log(mw_telemetry::Level::Error, "voxel_app", e);
    eprintln!("{e}");
}

/// 换到 `want`，不行就往下退：最高档退到高档，再不行用标准档。返回实际用上的。
/// `room` 查最高档的显存够不够。
fn settle(
    gpu: &mut Renderer,
    want: ShaderTier,
    room: impl Fn(&Renderer) -> Result<(), String>,
) -> ShaderTier {
    let steps: &[ShaderTier] = match want {
        ShaderTier::Top => &[ShaderTier::Top, ShaderTier::High],
        _ => &[want],
    };
    for &step in steps {
        let fits = match step {
            ShaderTier::Top => room(gpu),
            _ => Ok(()),
        };
        match fits.and_then(|()| view::set_shaders(gpu, tier(step))) {
            Ok(()) => return step,
            Err(e) => report(&e),
        }
    }
    if let Err(e) = view::set_shaders(gpu, Tier::Baseline) {
        report(&e);
    }
    ShaderTier::Standard
}

/// 设置里的超分方式对应渲染器的哪种算法。
pub(super) fn method(settings: &Settings) -> UpscaleMethod {
    match settings.upscale.method() {
        settings::UpscaleMethod::General => UpscaleMethod::General,
        settings::UpscaleMethod::Own => UpscaleMethod::Own,
        settings::UpscaleMethod::XessSr => UpscaleMethod::XessSr,
    }
}

/// 窗口像素多过它（介于 2K 和 4K 之间），“自动”比例才降。
const MANY_PIXELS: u64 = 6_000_000;

/// “自动”渲染比例，百分比：高档以上、像素又多时按每边三分之二绘制，靠超分补回细节。
/// macOS 的超分还没有真机验证，不降。
fn auto_scale([w, h]: [u32; 2], tier: Tier, upscaling: bool) -> u8 {
    let heavy = matches!(tier, Tier::High | Tier::Top);
    let many = u64::from(w) * u64::from(h) > MANY_PIXELS;
    if heavy && many && upscaling && !cfg!(target_os = "macos") {
        67
    } else {
        100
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
        let chosen = forced == Tier::Baseline;
        let mut want = if chosen { tier(setting) } else { forced };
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
        crate::far_view::reset(gpu);
        #[cfg(feature = "lab")]
        crate::lab::apply(gpu, game);
        let mut got = gpu.voxels().map(|(v, _)| v.tier());
        if want == Tier::Top && got != Some(want) {
            view::set_shaders(gpu, Tier::High).unwrap_or_else(|e| report(&e));
            got = gpu.voxels().map(|(v, _)| v.tier());
        }
        // 启动参数指定的没能启用时，不动玩家的设置。
        let settled = (chosen && got != Some(tier(setting))).then_some(match got {
            Some(Tier::High) => ShaderTier::High,
            _ => ShaderTier::Standard,
        });
        Ok(Self {
            setting,
            settled,
            roomy: 0,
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
            self.keep_shaders(got);
        }
    }

    /// 想用的档位没能启用：把设置改成实际用的 `got`，并告诉玩家。
    fn keep_shaders(&mut self, got: ShaderTier) {
        self.shaders.setting = got;
        self.vui.ui.ui.settings.shaders = got;
        self.save_settings_now();
        self.set_notice(mw_ui::i18n::tr(match got {
            ShaderTier::High => "desk.shaders.top_failed",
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
                self.keep_shaders(got);
            }
            return;
        }
        self.shaders.roomy = pixels;
    }

    /// 光晕、渲染比例和超分交给渲染器。需要的管线在后台编译，编好前先用普通放大。
    pub(super) fn apply_quality(&mut self) {
        if let Err(e) = self.gpu.set_glow(self.vui.ui.ui.settings.glow) {
            crate::diag::log(mw_telemetry::Level::Error, "voxel_app", &e);
            self.vui.ui.ui.settings.glow = false;
            self.set_notice(mw_ui::i18n::tr("desk.glow.failed"));
        }
        self.gpu.set_depth_blur(self.vui.ui.ui.settings.depth_blur);
        // 按实际启用的档位算，启动参数指定的也算在内。
        let tier = self.gpu.voxels().map_or(Tier::Baseline, |(v, _)| v.tier());
        let size = self.window.inner_size().into();
        let s = &mut self.vui.ui.ui.settings;
        s.upscale.auto_scale = auto_scale(size, tier, !self.shaders.unavailable);
        // 最高档没有多重采样，玩家没选过时替他打开时域抗锯齿。
        s.upscale.needs_smoothing = tier == Tier::Top;
        let u = s.upscale;
        self.shaders.warned &= u.temporal();
        self.gpu.set_quality(Quality {
            scale: f32::from(u.scale()) / 100.,
            temporal: u.temporal(),
            sharpness: u.sharpness,
            method: method(&self.vui.ui.ui.settings),
        });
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
        let line = mw_ui::i18n::tr_args(
            "desk.hud.dbg_scene",
            &[
                ("w", &w.to_string()),
                ("h", &h.to_string()),
                ("up", &mw_ui::i18n::tr(&format!("desk.hud.upscale.{state}"))),
            ],
        );
        #[cfg(feature = "lab")]
        if let Some(sent) = crate::lab::frame_line(&self.gpu) {
            return format!("{line} · {sent}");
        }
        line
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mw_graphics::voxel::{pack::ShaderPack, textures::TileSet};

    #[test]
    fn the_top_tier_falls_back_to_high_without_room() {
        let Ok(mut gpu) = Renderer::offscreen([64, 64], false) else {
            return;
        };
        gpu.enable_voxels(&TileSet::placeholder(4), &ShaderPack::builtin())
            .expect("着色器包");
        let on = |gpu: &mut Renderer| gpu.voxels().map(|(v, _)| v.tier());
        let full = |_: &Renderer| Err("装不下".to_owned());
        assert_eq!(settle(&mut gpu, ShaderTier::Top, full), ShaderTier::High);
        assert_eq!(on(&mut gpu), Some(Tier::High));
        let got = settle(&mut gpu, ShaderTier::Top, Renderer::room_for_top);
        assert_eq!((got, on(&mut gpu)), (ShaderTier::Top, Some(Tier::Top)));
    }

    #[test]
    fn automatic_scale_drops_only_for_many_pixels_on_heavy_tiers() {
        let low = if cfg!(target_os = "macos") { 100 } else { 67 };
        let (uhd, qhd) = ([3840, 2160], [2560, 1440]);
        assert_eq!(auto_scale(uhd, Tier::High, true), low);
        assert_eq!(auto_scale(uhd, Tier::Top, true), low);
        assert_eq!(auto_scale(uhd, Tier::Low, true), 100);
        assert_eq!(auto_scale(qhd, Tier::High, true), 100);
        assert_eq!(auto_scale(uhd, Tier::High, false), 100, "超分用不了");
    }
}
