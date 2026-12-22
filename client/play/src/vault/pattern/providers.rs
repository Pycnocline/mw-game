//! 供料终端在单机里的入口。

use super::ProviderView;
use crate::game::VoxelGame;
use mw_items::ItemStack;
use mw_world::BlockPos;

impl VoxelGame {
    /// 供料终端的分组，按组名再按位置排。
    pub fn pattern_providers(&mut self, term: BlockPos) -> Vec<ProviderView> {
        let Some(p) = self.dim.simulation.edit(mw_mod_vault::VAULT_ID) else {
            return Vec::new();
        };
        let Some(net) = p.vault.as_mut() else {
            return Vec::new();
        };
        let items = &p.base.items;
        let world = self.dim.streamer.world();
        let title = |named: &str| {
            items
                .id(named.strip_prefix("base:").unwrap_or(named))
                .map_or_else(
                    || crate::look_info::readable_name(named),
                    |i| crate::i18n::item_def_name(items.get(i)),
                )
        };
        net.providers_view(term, items, world, &*self.registry, &title)
    }

    /// 把手上的卡放进空位。卡的种类要和方块对得上。
    pub fn pattern_insert(&mut self, pos: BlockPos, slot: usize, stack: ItemStack) -> bool {
        let Some(p) = self.dim.simulation.edit(mw_mod_vault::VAULT_ID) else {
            return false;
        };
        let world = self.dim.streamer.world();
        p.vault.as_mut().is_some_and(|net| {
            net.card_insert(pos, slot, stack, &p.base.items, world, &*self.registry)
        })
    }

    /// 从方块里取下一张卡，变回卡物品。
    pub fn pattern_eject(&mut self, pos: BlockPos, slot: usize) -> Option<ItemStack> {
        let p = self.dim.simulation.edit(mw_mod_vault::VAULT_ID)?;
        p.vault.as_mut()?.card_eject(pos, slot, &p.base.items)
    }
}
