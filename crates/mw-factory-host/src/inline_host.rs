//! 直插方块的宿主接线：世界事件、设置文本的换算与回显。

use crate::industry::Industry;
use mw_mod_factory::{inline_item, InlineWant};
use mw_mod_logistics::site::{ChestAccess, InlineKind, RecipeInputs};
use mw_world::{BlockPos, World, WorldEvent};

/// 解析好的一项直插设置，物品已换成编号。
pub(crate) enum InlineEdit {
    Allow(Vec<u32>),
    Count(u32, u32),
    Share(Vec<u8>),
}

/// 过滤与调节方块白名单的上限、每个出口的份额范围。
const ALLOW_MAX: usize = 9;
const SHARES: std::ops::RangeInclusive<u8> = 1..=16;

impl Industry {
    pub(crate) fn run_inline(
        &mut self,
        world: &World,
        chests: &mut impl ChestAccess,
        events: &[WorldEvent],
    ) {
        self.inline.note(events);
        let shop = &self.shop;
        let recipes = |pos: BlockPos| -> RecipeInputs {
            shop.recipes_at(pos)
                .iter()
                .map(|r| (r.id, r.inputs.iter().map(|&(i, _)| i).collect()))
                .collect()
        };
        self.inline.rebuild(world, &shop.factory, chests, &recipes);
    }

    pub(crate) fn inline_edit(&self, want: InlineWant<'_>) -> Result<InlineEdit, String> {
        Ok(match want {
            InlineWant::Allow(keys) => InlineEdit::Allow(self.resolve(&keys)?),
            InlineWant::Count(key, n) => InlineEdit::Count(self.resolve(&[key])?[0], n),
            InlineWant::Share(shares) => InlineEdit::Share(shares),
        })
    }

    /// 这格能不能接受这项设置。
    pub(crate) fn inline_fits(&self, cell: BlockPos, edit: &InlineEdit) -> bool {
        let kind = self.inline.known_kind(cell);
        match edit {
            InlineEdit::Allow(ids) => {
                matches!(kind, Some(InlineKind::Filter | InlineKind::Regulator))
                    && ids.len() <= ALLOW_MAX
            }
            InlineEdit::Count(..) => kind == Some(InlineKind::Regulator),
            InlineEdit::Share(shares) => {
                kind == Some(InlineKind::Splitter)
                    && shares.len() <= 5
                    && shares.iter().all(|s| SHARES.contains(s))
            }
        }
    }

    pub(crate) fn configure_inline(
        &mut self,
        cell: BlockPos,
        edit: InlineEdit,
    ) -> Result<(), String> {
        if !self.inline_fits(cell, &edit) {
            return Err(format!("{cell:?} 设置被拒绝：这个方块不接受"));
        }
        let mut cfg = self.inline.cfg(cell);
        match edit {
            InlineEdit::Allow(ids) => cfg.allow = ids,
            InlineEdit::Count(item, 0) => {
                cfg.counts.remove(&item);
            }
            InlineEdit::Count(item, n) => {
                cfg.counts.insert(item, n);
            }
            InlineEdit::Share(shares) => cfg.shares = shares,
        }
        self.inline.set(cell, cfg);
        Ok(())
    }

    /// 一格直插方块现有的设置，用 [`Industry::configure`] 的文本编码。
    pub(crate) fn inline_config_of(&self, cell: BlockPos) -> Vec<String> {
        let items = self.items();
        let key = |i: u32| items.get(mw_items::ItemId(i)).key.as_str();
        let cfg = self.inline.cfg(cell);
        let allow = cfg.allow.iter().map(|&i| key(i)).collect();
        let mut out = match self.inline.known_kind(cell) {
            Some(InlineKind::Filter | InlineKind::Regulator) => {
                vec![inline_item(&InlineWant::Allow(allow))]
            }
            Some(InlineKind::Splitter) => {
                vec![inline_item(&InlineWant::Share(cfg.shares.clone()))]
            }
            _ => Vec::new(),
        };
        for (&item, &n) in &cfg.counts {
            out.push(inline_item(&InlineWant::Count(key(item), n)));
        }
        out
    }
}
