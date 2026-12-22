//! 推送件按规则卡片筛选：表单里选了“规则卡片”，接着在只有一行的名单页上编规则。

use super::{tier, FormTarget, LIST_CAP};
use crate::voxel_ui::VoxelUi;
use mw_items::ItemId;
use mw_play::sorter_api::cover::{cover_item, CoverTarget, CoverWant};
use mw_play::VoxelGame;
use mw_ui::i18n::{tr, tr_args};
use mw_ui::{FormChoice, FormValue, ListChoice, ListRow, UiAction};

/// 正在名单页上编规则的推送件。
pub(in crate::voxel_ui) struct CoverRules {
    target: CoverTarget,
    pull: bool,
}

impl VoxelUi {
    /// 表单要的是规则卡片时打开名单页，返回给玩家看的提示；不是这种情况返回 `None`。
    pub(super) fn open_cover_rules(
        &mut self,
        target: &FormTarget,
        form: &FormChoice,
    ) -> Option<String> {
        let FormTarget::Cover(target) = target else {
            return None;
        };
        let by_rule = matches!(form.values.get(1), Some(FormValue::Choice(1)));
        if form.remove || !target.item.starts_with("cover_push") || !by_rule {
            return None;
        }
        let row = ListRow {
            label: tr(&format!("ui.cover.face.{}", target.face)),
            items: Vec::new(),
            rule: self.local.cover_rule.take(),
        };
        let reg = self.ui.items();
        let bag = &self.ui.player().inv;
        let mut held: Vec<ItemId> = (0..bag.len())
            .filter_map(|i| bag.get(i).map(|s| s.item))
            .collect();
        held.sort();
        held.dedup();
        let candidates = held.iter().map(|&id| (id, reg.get(id).key.clone()));
        let candidates = candidates.collect();
        let title = tr_args(
            "ui.cover.title",
            &[("face", &tr(&format!("ui.cover.face.{}", target.face)))],
        );
        self.ui.ui.open_list(title, vec![row], candidates, LIST_CAP);
        self.local.cover_rules_at = Some(CoverRules {
            target: target.clone(),
            pull: matches!(form.values.first(), Some(FormValue::Choice(1))),
        });
        self.ui.notify(UiAction::Opened);
        Some(tr("ui.cover.rule_hint"))
    }

    /// 名单页点了“应用”：正在编推送件规则时写进那一面并返回提示，否则返回 `None`。
    pub(in crate::voxel_ui) fn apply_cover_rules(
        &mut self,
        game: &mut VoxelGame,
        choice: &ListChoice,
    ) -> Option<String> {
        let CoverRules { target, pull } = self.local.cover_rules_at.take()?;
        let tier = tier(&target.item);
        let want = match choice.rules.first() {
            Some(Some(rule)) => CoverWant::PushRule { pull, tier, rule },
            // 没设规则就按这一行手选的物品。
            _ => {
                let reg = self.ui.items();
                let row = choice.rows.first().map(Vec::as_slice).unwrap_or_default();
                let keys = row.iter().map(|&i| reg.get(i).key.as_str()).collect();
                CoverWant::Push { pull, tier, keys }
            }
        };
        let spec = cover_item(target.face, Some(&want));
        Some(self.write_specs(game, target.pos, vec![spec]))
    }
}
