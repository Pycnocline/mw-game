//! 库网合成终端的合成接口：按 3×3 摆放查配方，材料从终端所在的网络里取。
//!
//! 摆放只是一组物品编号（每格一件，与背包合成格同样的配方匹配）。这里不碰玩家背包：
//! 成品交给调用方放进背包，放不下的由调用方处理。取料中途缺料会把已取的全部放回网络。

use crate::game::VoxelGame;
use mw_items::{Grid, ItemId, ItemStack};
use mw_vault::media::Medium;
use mw_vault::terminal::Terminal;
use mw_world::BlockPos;
use std::collections::HashMap;

/// 一次连续制作的上限。
const MAX_REPEAT: u32 = 64;

/// 合成区的摆放，每格一个物品编号。
pub type Pattern = [Option<u32>; 9];

/// 当前摆放能做出什么，以及网络里的材料够不够做一份。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CraftPreview {
    pub item: u32,
    pub count: u32,
    pub ready: bool,
}

fn grid_of(pattern: &Pattern) -> Grid {
    let mut g = Grid::new(3, 3);
    for (i, k) in pattern.iter().enumerate() {
        if let Some(k) = k {
            g.cells.set(i, Some(ItemStack::new(ItemId(*k), 1)));
        }
    }
    g
}

impl VoxelGame {
    /// 摆放对应的配方：成品与各配料用量。没有配方时为 `None`。
    fn craft_plan(&self, pattern: &Pattern) -> Option<(ItemStack, Vec<ItemStack>)> {
        let recipe = grid_of(pattern).find(self.recipes())?;
        Some((recipe.output, recipe.ingredients()))
    }

    /// 摆放的成品预览。终端不在线或没有对应配方时为 `None`。
    pub fn vault_craft_preview(
        &mut self,
        term: BlockPos,
        pattern: &Pattern,
    ) -> Option<CraftPreview> {
        let (out, need) = self.craft_plan(pattern)?;
        let entries = self.vault_entries(term, &Terminal::default())?;
        let have: HashMap<u32, u64> = entries
            .iter()
            .filter(|e| e.medium == Medium::Item)
            .map(|e| (e.key, e.count))
            .collect();
        let ready = need
            .iter()
            .all(|s| have.get(&s.item.0).copied().unwrap_or(0) >= u64::from(s.count));
        Some(CraftPreview {
            item: out.item.0,
            count: out.count,
            ready,
        })
    }

    /// 按摆放制作：从网络取料，返回成品（多份合并成一件堆叠，由调用方放进背包）。
    /// `all` 为真时连续做到材料用完或达到上限。一份也做不出时返回 `None`。
    pub fn vault_craft(
        &mut self,
        term: BlockPos,
        pattern: &Pattern,
        all: bool,
    ) -> Option<ItemStack> {
        let (out, need) = self.craft_plan(pattern)?;
        let mut made = 0u32;
        for _ in 0..if all { MAX_REPEAT } else { 1 } {
            let mut taken: Vec<(u32, u32)> = Vec::new();
            let mut short = false;
            for s in &need {
                let got = self.vault_take_item(term, s.item.0, s.count);
                if got > 0 {
                    taken.push((s.item.0, got));
                }
                if got < s.count {
                    short = true;
                    break;
                }
            }
            if short {
                for (k, n) in taken {
                    self.vault_put_item(term, k, n);
                }
                break;
            }
            made += 1;
        }
        (made > 0).then(|| ItemStack::new(out.item, out.count * made))
    }
}
