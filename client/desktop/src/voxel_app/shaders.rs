//! 光影档位：开局按设置或启动参数选，游戏里改设置当场换。出错时退回标准档并提示。

use super::Play;
use crate::voxel_view as view;
use mw_graphics::{voxel::pack::Tier, Renderer};
use mw_play::VoxelGame;
use mw_ui::settings::ShaderTier;

/// 设置里最近一次应用过的光影选择。`--high` 只管开局，不改设置，
/// 所以要记住设置本身的值，改别的选项时才不会把它换掉。
pub(super) struct Shaders {
    setting: ShaderTier,
    /// 开局想用高档却没能启用。
    failed: bool,
}

impl Shaders {
    /// 打开体素渲染器。高档不可用时渲染器自己会用标准档。
    pub(super) fn start(
        gpu: &mut Renderer,
        game: &VoxelGame,
        forced: bool,
        setting: ShaderTier,
    ) -> Result<Self, String> {
        let high = forced || setting == ShaderTier::High;
        for line in view::enable(gpu, &game.tile_blocks(), &game.tile_names(), high)? {
            eprintln!("{line}");
        }
        let got = gpu.voxels().map(|(v, _)| v.tier());
        Ok(Self {
            setting,
            failed: high && got != Some(Tier::High),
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
            if let Err(e) = view::set_shaders(&mut self.gpu, want == ShaderTier::High) {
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
}
