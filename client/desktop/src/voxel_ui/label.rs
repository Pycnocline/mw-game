//! 管线标签选择器：手持打标器右键管线打开，点“应用”时对整张网络打标。

use super::VoxelUi;
use mw_play::{LabelerAction, TagLook, VoxelGame, NAME_MAX};
use mw_ui::i18n::{tr, tr_args};
use mw_ui::{TagChoice, UiAction};
use mw_world::BlockPos;

impl VoxelUi {
    /// 手持打标器右键管线：带着标签现有的名称、图标和颜色打开选择器。
    pub(super) fn open_label(&mut self, game: &VoxelGame, pos: BlockPos, tag: u16) {
        let palette = match crate::tag_palette::parse(include_str!(
            "../../../../assets/packs/default/models/tags.json"
        )) {
            Ok(p) => p,
            Err(e) => return eprintln!("标签调色板读取失败：{e}"),
        };
        let look = game.tag_look(tag);
        let choice = TagChoice {
            tag,
            name: look.name,
            icon: look.icon,
            color: look.color,
        };
        self.ui.ui.open_label(choice, palette, NAME_MAX);
        self.label_at = Some(pos);
        self.ui.notify(UiAction::Opened);
    }

    /// 选择器点了“应用”：登记外观并对整张网络打标，返回给玩家看的提示。
    pub fn apply_tag(&mut self, game: &mut VoxelGame, c: TagChoice) -> String {
        let Some(pos) = self.label_at.take() else {
            return String::new();
        };
        let look = TagLook {
            name: c.name,
            icon: c.icon,
            color: c.color,
        };
        if game.remote_label(pos, c.tag, &look) {
            return tr_args("desk.vui.tag_sent", &[("tag", &c.tag.to_string())]);
        }
        match game.label(c.tag, look, &LabelerAction::Network(pos)) {
            Some(Ok(0)) => tr_args("desk.vui.tag_unchanged", &[("tag", &c.tag.to_string())]),
            Some(Ok(n)) => tr_args(
                "desk.vui.tag_applied",
                &[("n", &n.to_string()), ("tag", &c.tag.to_string())],
            ),
            Some(Err(e)) => tr_args("desk.vui.tag_unsaved", &[("err", &format!("{e:?}"))]),
            None => tr("desk.vui.factory_off"),
        }
    }
}
