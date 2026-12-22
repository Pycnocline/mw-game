//! 光影档位、渲染比例与超分。
//!
//! 光影档位：开局按设置或启动参数选，游戏里改设置当场换。出错时退回标准档并提示。

use super::Play;
use crate::voxel_view as view;
use mw_graphics::{voxel::pack::Tier, Quality, Renderer};
use mw_play::VoxelGame;
use mw_ui::settings::ShaderTier;

/// 设置里最近一次应用过的光影选择。`--low` 和 `--high` 只管开局，不改设置，
/// 所以要记住设置本身的值，改别的选项时才不会把它换掉。
pub(super) struct Shaders {
    setting: ShaderTier,
    /// 开局想用的档位没能启用。
    failed: bool,
    /// 已经提示过超分用不了，重新打开超分前不再提示。
    warned: bool,
}

/// 设置里的档位对应哪一档着色器。
fn tier(setting: ShaderTier) -> Tier {
    match setting {
        ShaderTier::Standard => Tier::Baseline,
        ShaderTier::Low => Tier::Low,
        ShaderTier::High => Tier::High,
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
        let want = match forced {
            Tier::Baseline => tier(setting),
            forced => forced,
        };
        for line in view::enable(gpu, &game.tile_blocks(), &game.tile_names(), want)? {
            eprintln!("{line}");
        }
        let got = gpu.voxels().map(|(v, _)| v.tier());
        Ok(Self {
            setting,
            failed: got != Some(want),
            warned: false,
        })
    }
}

impl Play {
    /// 设置里的光影改了就当场换，世界不重新加载。
    pub(super) fn apply_shaders(&mut self) {
        let want = self.vui.ui.ui.settings.shaders;
        let mut failed = std::mem::take(&mut self.shaders.failed);
        if want != self.shaders.setting {
            self.shaders.setting = want;
            if let Err(e) = view::set_shaders(&mut self.gpu, tier(want)) {
                crate::diag::log(mw_telemetry::Level::Error, "voxel_app", &e);
                eprintln!("{e}");
                failed = true;
            }
        }
        if failed {
            self.shaders.setting = ShaderTier::Standard;
            self.vui.ui.ui.settings.shaders = ShaderTier::Standard;
            self.save_settings_now();
            self.set_notice(mw_ui::i18n::tr("desk.shaders.failed"));
        }
    }
    /// 渲染比例和超分交给渲染器。需要的管线在后台编译，编好前先用普通放大。
    pub(super) fn apply_quality(&mut self) {
        let u = self.vui.ui.ui.settings.upscale;
        self.shaders.warned &= u.temporal();
        self.gpu.set_quality(Quality {
            scale: u.scale as f32 / 100.,
            temporal: u.temporal(),
            sharpness: u.sharpness,
        });
    }

    /// 每帧看一眼超分有没有启用失败。只在玩家自己打开时提示，且只提示一次；
    /// 设置保留，换台电脑或驱动后仍可用。
    pub(super) fn watch_quality(&mut self) {
        let asked = self.vui.ui.ui.settings.upscale.temporal == Some(true);
        if !asked || self.shaders.warned || self.gpu.render_size().1.is_none() {
            return;
        }
        self.shaders.warned = true;
        self.set_notice(mw_ui::i18n::tr("desk.upscale.unavailable"));
    }

    /// F3 里的一行：场景实际绘制的尺寸，以及超分是否真的在用。
    pub(super) fn resolution_line(&self) -> String {
        let ([w, h], problem) = self.gpu.render_size();
        let state = if self.gpu.upscaling() {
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
