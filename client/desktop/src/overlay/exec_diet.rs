//! `/diet`：查看当前饮食状态（饱食、饱和、营养与多样性）。饮食规则已统一，不再切换强度。

use super::Overlay;
use crate::gameui::GameUi;
use mw_chat::DietLevel;
use mw_play::VoxelGame;
use mw_ui::i18n::{tr, tr_args};

impl Overlay {
    pub(super) fn diet_command(
        &mut self,
        level: Option<DietLevel>,
        game: &mut VoxelGame,
        _ui: &GameUi,
    ) {
        if level.is_some() {
            return self.say_fail(tr("desk.exec.diet_unified"));
        }
        let h = game.hunger_view();
        let n = game.nutrition();
        let sat = format!("{:.1}", h.saturation as f32 / 1000.0);
        self.say_ok(tr_args(
            "desk.exec.diet_status",
            &[
                ("bar", &h.bar.to_string()),
                ("max", &h.max.to_string()),
                ("sat", &sat),
                ("g", &n.nutrients[0].to_string()),
                ("p", &n.nutrients[1].to_string()),
                ("m", &n.nutrients[2].to_string()),
                ("d", &n.nutrients[3].to_string()),
                ("variety", &n.variety.to_string()),
            ],
        ));
    }
}
