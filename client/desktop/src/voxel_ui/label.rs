//! 管线标签选择器：手持打标器右键管线打开，点“应用”时对整张网络打标。

use super::VoxelUi;
use mw_play::{LabelerAction, TagLook, VoxelGame, NAME_MAX};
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
        let look = game
            .conduits()
            .and_then(|c| c.looks().get(tag))
            .cloned()
            .unwrap_or_default();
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
        match game.label(c.tag, look, &LabelerAction::Network(pos)) {
            Some(Ok(0)) => format!("标签 {} 没有改动", c.tag),
            Some(Ok(n)) => format!("已给 {n} 段管线打上标签 {}", c.tag),
            Some(Err(e)) => format!("标签未保存：{e:?}"),
            None => "工厂玩法包未启用".to_string(),
        }
    }
}
