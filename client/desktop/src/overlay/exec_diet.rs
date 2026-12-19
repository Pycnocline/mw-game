//! `/diet`：查看或设置饮食强度。

use super::Overlay;
use crate::{gameui::GameUi, survival::Mode};
use mw_chat::DietLevel;
use mw_play::{Intensity, VoxelGame};
use mw_ui::i18n::{tr, tr_args};

fn diet_name(i: Intensity) -> String {
    tr(match i {
        Intensity::Relaxed => "desk.exec.diet_relaxed",
        Intensity::Standard => "desk.exec.diet_standard",
        Intensity::Strict => "desk.exec.diet_strict",
    })
}

impl Overlay {
    pub(super) fn diet_command(
        &mut self,
        level: Option<DietLevel>,
        game: &mut VoxelGame,
        ui: &GameUi,
    ) {
        let Some(level) = level else {
            return self.say_ok(tr_args(
                "desk.exec.diet_show",
                &[("level", &diet_name(game.diet()))],
            ));
        };
        let to = match level {
            DietLevel::Relaxed => Intensity::Relaxed,
            DietLevel::Standard => Intensity::Standard,
            DietLevel::Strict => Intensity::Strict,
        };
        let force = self.may_cheat(ui.mode() == Mode::Creative);
        if game.set_diet(to, force) {
            self.say_ok(tr_args("desk.exec.diet_set", &[("level", &diet_name(to))]));
        } else if game.diet() == to {
            self.say_ok(tr_args("desk.exec.diet_same", &[("level", &diet_name(to))]));
        } else {
            self.say_fail(tr("desk.exec.diet_lower_only"));
        }
    }
}
