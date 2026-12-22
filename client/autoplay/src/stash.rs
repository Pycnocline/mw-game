//! 箱子：背包快满时把眼下用不着的存起来，记得放在哪，要用时回去取。

use crate::bot::{Bot, Stuck};
use crate::make::boxed;
use crate::path::mid;
use mw_world::{BlockPos, ToolKind};
use std::collections::BTreeMap;

/// 这么近的箱子就走过去存。
const NEAR: f32 = 60.0;
/// 箱子格数。
const SLOTS: usize = 27;

/// 一只自己摆的箱子和记得的存货。
#[derive(Clone, Debug)]
pub struct Stash {
    at: BlockPos,
    goods: BTreeMap<String, u32>,
    used: usize,
}

impl Bot {
    /// 空着的背包格数。
    pub(crate) fn room(&self) -> usize {
        self.inv.inv.slots().iter().filter(|s| s.is_none()).count()
    }

    /// 把用不着的存进箱子。
    pub(crate) fn stow(&mut self) -> Result<(), Stuck> {
        if self.stowing {
            return Err("正在存东西".into());
        }
        self.stowing = true;
        let out = self.stow_inner();
        self.stowing = false;
        out
    }

    fn stow_inner(&mut self) -> Result<(), Stuck> {
        let i = self.a_stash()?;
        let at = self.stashes[i].at;
        self.open(at, |o| o.chest.is_some())?;
        for slot in 0..self.inv.inv.slots().len() {
            let Some(s) = self.inv.inv.get(slot) else {
                continue;
            };
            let key = self.items.get(s.item).key.clone();
            if !self.spare(slot, &key) {
                continue;
            }
            let Some(to) = self.chest_slots(at)?.iter().position(|n| *n == 0) else {
                break;
            };
            self.click_slot(slot)?;
            self.click(boxed(at, 4, to, s.count))?;
            *self.stashes[i].goods.entry(key).or_default() += s.count;
        }
        self.stashes[i].used = self.chest_slots(at)?.iter().filter(|n| **n > 0).count();
        Ok(())
    }

    /// 有空位的箱子，没有就新做一只摆下。
    fn a_stash(&mut self) -> Result<usize, Stuck> {
        let me = self.feet();
        let fits = |s: &Stash| s.used + 6 < SLOTS && mid(s.at).distance(me) < NEAR;
        if let Some(i) = self.stashes.iter().position(fits) {
            return Ok(i);
        }
        self.obtain("chest", 1, 1)?;
        let at = self.set_near("chest")?;
        self.stashes.push(Stash {
            at,
            goods: BTreeMap::new(),
            used: 0,
        });
        Ok(self.stashes.len() - 1)
    }

    fn chest_slots(&mut self, at: BlockPos) -> Result<Vec<u32>, Stuck> {
        let chest = self.game.chest_at(at).ok_or("箱子不见了")?;
        let chest = chest.read().unwrap_or_else(|e| e.into_inner());
        Ok(chest
            .slots()
            .iter()
            .map(|s| s.map_or(0, |s| s.count))
            .collect())
    }

    /// 这一格眼下用不着：不是留用的，不是垫脚、烧火和随身的家当，也不是最好的那把工具。
    fn spare(&self, slot: usize, key: &str) -> bool {
        const CARRY: [&str; 8] = [
            "cobble",
            "coal",
            "charcoal",
            "torch",
            "bed",
            "plank",
            "stick",
            "workbench",
        ];
        let kept = self.kept.get(key).is_some_and(|n| *n > 0);
        let sought = self.chasing.iter().any(|k| k == key);
        if kept
            || sought
            || CARRY.contains(&key)
            || key.ends_with("_sword")
            || key.starts_with("log")
        {
            return false;
        }
        let best = [ToolKind::Pickaxe, ToolKind::Axe, ToolKind::Shovel]
            .into_iter()
            .filter_map(|k| self.best_tool(k))
            .any(|(at, _)| at == slot);
        !best
    }

    /// 箱子里记得有 `item` 就去取，取多少算多少。
    pub(crate) fn fetch(&mut self, item: &str, n: u32) {
        while self.free(item) < n && !self.stowing {
            let has = |s: &Stash| s.goods.get(item).is_some_and(|n| *n > 0);
            let Some(i) = self.stashes.iter().position(has) else {
                return;
            };
            self.stowing = true;
            let got = self.take_out(i, item);
            self.stowing = false;
            if let Err(e) = got {
                self.stashes[i].goods.remove(item);
                self.diary.note(format!("没能从箱子取 {item}：{e}"));
            }
        }
    }

    fn take_out(&mut self, i: usize, item: &str) -> Result<(), Stuck> {
        let at = self.stashes[i].at;
        let id = self.id(item)?;
        self.open(at, |o| o.chest.is_some())?;
        let slots: Vec<(usize, u32)> = {
            let chest = self.game.chest_at(at).ok_or("箱子不见了")?;
            let chest = chest.read().unwrap_or_else(|e| e.into_inner());
            let all = chest.slots().iter().enumerate();
            all.filter_map(|(k, s)| s.filter(|s| s.item == id).map(|s| (k, s.count)))
                .collect()
        };
        for (slot, count) in slots {
            self.click(boxed(at, 0, slot, count))?;
        }
        self.stashes[i].goods.remove(item);
        self.stashes[i].used = self.chest_slots(at)?.iter().filter(|n| **n > 0).count();
        Ok(())
    }
}
