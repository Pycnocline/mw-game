//! 聊天命令对背包和模式的操作：切换模式、给物品、清空背包。

use super::GameUi;
use crate::survival::Mode;
use mw_chat::names::{bare_name, closest, find};
use mw_items::{ItemId, ItemStack};

impl GameUi {
    pub fn mode(&self) -> Mode {
        self.host.mode()
    }

    /// 切到指定模式，背包随之互换。已经是该模式返回 `false`。
    pub fn set_mode(&mut self, mode: Mode) -> bool {
        if self.host.mode() == mode {
            return false;
        }
        self.host.toggle_mode();
        true
    }

    /// 按标准名（`base:` 可省）、显示名或唯一的名字开头找物品，不分大小写；
    /// 找不到时列出最接近的标准名。
    pub fn find_item(&self, word: &str) -> Result<ItemId, String> {
        let w = bare_name(word);
        if let Some(id) = self.items.id(&w) {
            return Ok(id);
        }
        let list = mw_ui::i18n::item_names(&self.items);
        if let Some(n) = find(&list, word) {
            if let Some(id) = self.items.id(&bare_name(&n.id)) {
                return Ok(id);
            }
        }
        let mut starts = self
            .items
            .ids()
            .filter(|&i| !w.is_empty() && self.items.get(i).key.starts_with(&w));
        if let (Some(one), None) = (starts.next(), starts.next()) {
            return Ok(one);
        }
        let near: Vec<String> = closest(&list, word, 5)
            .iter()
            .map(|n| format!("{} {}", n.id, n.label))
            .collect();
        Err(if near.is_empty() {
            mw_ui::i18n::tr_args("desk.cmd.no_item", &[("word", word)])
        } else {
            let names = near.join(&mw_ui::i18n::tr("desk.cmd.list_sep"));
            mw_ui::i18n::tr_args("desk.cmd.item_near", &[("word", word), ("names", &names)])
        })
    }

    /// 把 `count` 个物品放进背包，返回实际放进去的数量和物品名。
    pub fn give(&mut self, item: &str, count: u32) -> Result<(u32, String), String> {
        let id = self.find_item(item)?;
        let name = mw_ui::i18n::item_def_name(self.items.get(id));
        let (mut left, stack) = (count, self.items.max_stack(id).max(1));
        while left > 0 {
            let n = left.min(stack);
            if self
                .host
                .inv_mut()
                .give(&self.items, ItemStack::new(id, n))
                .is_some()
            {
                break;
            }
            left -= n;
        }
        match count - left {
            0 => Err(mw_ui::i18n::tr("desk.cmd.inventory_full")),
            got => Ok((got, name)),
        }
    }

    /// 清空背包、升级槽、背部槽、收纳包、饰品槽和护甲槽。
    pub fn clear_inventory(&mut self) {
        let p = self.host.inv_mut();
        for inv in [
            &mut p.inv,
            &mut p.upgrades,
            &mut p.back,
            &mut p.pack,
            &mut p.trinkets,
            &mut p.armor,
        ] {
            for i in 0..inv.len() {
                inv.set(i, None);
            }
        }
        p.cursor = Default::default();
        p.sync(&self.items);
    }
}
