//! `/diet`：查看或设置饮食强度。

use super::Overlay;
use crate::{gameui::GameUi, survival::Mode};
use mw_chat::DietLevel;
use mw_play::{Intensity, VoxelGame};

fn diet_name(i: Intensity) -> &'static str {
    match i {
        Intensity::Relaxed => "轻松（不用吃饭）",
        Intensity::Standard => "标准",
        Intensity::Strict => "严格",
    }
}

impl Overlay {
    pub(super) fn diet_command(
        &mut self,
        level: Option<DietLevel>,
        game: &mut VoxelGame,
        ui: &GameUi,
    ) {
        let Some(level) = level else {
            return self.say_ok(format!("饮食强度：{}", diet_name(game.diet())));
        };
        let to = match level {
            DietLevel::Relaxed => Intensity::Relaxed,
            DietLevel::Standard => Intensity::Standard,
            DietLevel::Strict => Intensity::Strict,
        };
        let force = self.may_cheat(ui.mode() == Mode::Creative);
        if game.set_diet(to, force) {
            self.say_ok(format!("饮食强度改为{}", diet_name(to)));
        } else if game.diet() == to {
            self.say_ok(format!("已经是{}强度", diet_name(to)));
        } else {
            self.say_fail("饮食强度只能调低；创造模式或作弊开关打开时可调高");
        }
    }
}
