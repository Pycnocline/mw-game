//! 原地换档：手持更高档的同种机器右键旧机器，库存、在做的批次和设置留着。
//! 这里是单机；联机走 `remote/quick.rs`，由服务端换。

use crate::game::VoxelGame;
use crate::survival::{Mode, Survival};
use mw_actions::factory::machine_tier;
use mw_items::ItemStack;
use mw_world::{BlockPos, BlockRegistry};

impl VoxelGame {
    /// 本帧右键是不是一次换档。手里不是更高档的同种机器返回 `false`。
    pub(crate) fn upgrade_machine(
        &mut self,
        pos: BlockPos,
        survival: Option<&mut Survival<'_>>,
        notes: &mut Vec<String>,
    ) -> bool {
        let Some(s) = survival else { return false };
        let Some(held) = s.inv.held().filter(|h| h.data.is_none()) else {
            return false;
        };
        let Some(next) = self.bindings().block_of(held.item) else {
            return false;
        };
        // 运转中的外观变体按本来的方块认。
        let old = self
            .industry()
            .and_then(|i| i.read_machine(pos, |m| m.recipe_block()))
            .flatten();
        let Some(old) = old else { return false };
        let registry = self.registry();
        let (Some(from), Some(to)) = (registry.def(old), registry.def(next)) else {
            return false;
        };
        let (from, to) = (machine_tier(&from.name), machine_tier(&to.name));
        if from.0 != to.0 || to.1 <= from.1 {
            return false;
        }
        if s.mode == Mode::Survival {
            // 先确认旧机器放得回背包，放不下就什么都不动。
            let Some(back) = self.bindings().item_of(old) else {
                return false;
            };
            let slot = s.inv.selected;
            let before = s.inv.inv.get(slot);
            let rest = (held.count > 1).then(|| ItemStack::new(held.item, held.count - 1));
            s.inv.inv.set(slot, rest);
            if s.inv.give(s.items, ItemStack::new(back, 1)).is_some() {
                s.inv.inv.set(slot, before);
                notes.push(crate::i18n::tr("play.quick.full"));
                return true;
            }
        }
        if let Some(ind) = self.industry() {
            ind.keep_on_swap(pos);
        }
        self.set_block(pos, next);
        notes.push(crate::i18n::tr("play.quick.upgraded"));
        true
    }
}
