//! 准星信息面板：每帧算出要显示的行，F7 开关。

use super::quick::Looked;
use super::Play;
use mw_items::ItemId;
use mw_play::FrameOutput;
use mw_ui::LookCard;
use mw_world::{BlockPos, BlockRegistry};
use std::time::Duration;

impl Play {
    /// 算出本帧的准星信息卡交给界面。面板关着时没有卡；掉落物比目标方块近时显示掉落物。
    /// 按住 Shift（`expand`）展开详细行。顺便把“物品高级提示”开关同步给界面。
    pub(super) fn update_look(&mut self, out: &FrameOutput, expand: bool) {
        self.note_looked_at(out);
        self.overlay.pin.update(&mut self.game, out.target);
        let settings = &self.vui.ui.ui.settings;
        mw_ui::tips::set_advanced(settings.advanced_tips);
        // 指挥台俯视时没有准星，不出信息面板。
        let card = (settings.look_panel && !self.command.active())
            .then(|| self.look_card(out, expand))
            .flatten();
        self.vui.ui.ui.set_look(card);
    }

    /// 钉住的方块（F3+I）在世界里的线框。
    pub(super) fn pinned_cubes(&self) -> Vec<mw_scene::scene::Cube> {
        let cell = self.overlay.pin.cell().map(|c| c.to_array());
        cell.map_or_else(Vec::new, |c| super::view::outline_cubes(c, c))
    }

    /// 记下准星指着什么（与信息面板开关无关），交互菜单按它列项。
    fn note_looked_at(&mut self, out: &FrameOutput) {
        let held = self.vui.ui.with_survival(|s| mw_play::held_mining_tool(s));
        self.looked_at = out.target.and_then(|hit| {
            let info = self.game.look_info_held(out.target, false, held)?;
            let pos = [hit.cell.x, hit.cell.y, hit.cell.z];
            let block = self.game.block(BlockPos::new(pos[0], pos[1], pos[2]))?;
            let name = self.game.registry().def(block)?.name.clone();
            let title = info.lines.first()?.clone();
            Some(Looked::new(title, info.icon.map(ItemId), name, pos))
        });
    }

    fn look_card(&mut self, out: &FrameOutput, expand: bool) -> Option<LookCard> {
        let eye = out.camera.eye.to_array();
        let dir = self.game.player().look.direction().to_array();
        let reach = out.target.map_or(6.0, |h| h.distance);
        let held = self.vui.ui.with_survival(|s| mw_play::held_mining_tool(s));
        let info = self
            .game
            .look_drop(eye, dir, reach, expand)
            .or_else(|| self.game.look_info_held(out.target, expand, held))?;
        #[cfg_attr(not(feature = "factory"), allow(unused_mut))]
        let mut lines = info.lines;
        #[cfg(feature = "factory")]
        if self.holding_flow_tool() {
            // 放在标题下面，先看到这一下会怎样。
            if let Some(hint) = self.game.arrow_preview(out.target) {
                lines.insert(1.min(lines.len()), hint);
            }
        }
        Some(LookCard {
            icon: info.icon.map(ItemId),
            lines,
        })
    }

    #[cfg(feature = "factory")]
    fn holding_flow_tool(&mut self) -> bool {
        self.vui.ui.with_survival(|s| {
            let held = s.inv.held().map(|h| s.items.get(h.item));
            held.is_some_and(|i| i.key == mw_play::ARROW_ITEM)
        })
    }

    /// F7：开关准星信息面板，并记进设置。
    pub(super) fn toggle_look_panel(&mut self) {
        let s = &mut self.vui.ui.ui.settings;
        s.look_panel = !s.look_panel;
        let text = if s.look_panel {
            "desk.look.panel_on"
        } else {
            "desk.look.panel_off"
        };
        self.push_notice_for(mw_ui::i18n::tr(text), Duration::from_secs(2));
        self.save_settings_now();
    }
}
