//! 通用机柜窗口的游戏入口：读整柜内容、插一件部件、拆空一个插槽。规则在 `mw-rack-site`。

use crate::game::VoxelGame;
use mw_items::ItemStack;
use mw_world::BlockPos;

/// 窗口里的一个插槽。`parts` 是物品编号：定制机只有一件；服务器依次是机箱、处理器、内存、软件，
/// 缺的为 `None`。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CabinetSlot {
    pub parts: Vec<Option<(u32, String)>>,
}

/// 一个整柜。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CabinetPanel {
    /// 自下而上。
    pub slots: Vec<CabinetSlot>,
    /// 本柜给库网的算力和订单调度位。
    pub units: u32,
    pub order_slots: u32,
    pub power: u32,
}

impl VoxelGame {
    /// `pos` 处机柜的整柜内容；不是机柜返回 `None`。
    pub fn cabinet_panel(&mut self, pos: BlockPos) -> Option<CabinetPanel> {
        let p = self.dim.simulation.edit(mw_mod_vault::VAULT_ID)?;
        let items = &p.base.items;
        let net = p.vault.as_mut()?;
        let view = net.cabinet(pos)?;
        let totals = net.cabinet_totals(pos);
        let info = |name: Option<String>| {
            let id = items.id(&name?)?;
            Some((id.0, crate::i18n::item_def_name(items.get(id))))
        };
        let slots = view
            .slots
            .iter()
            .map(|s| CabinetSlot {
                parts: mw_vault_host::slot_items(s).into_iter().map(info).collect(),
            })
            .collect();
        Some(CabinetPanel {
            slots,
            units: totals.units,
            order_slots: totals.slots,
            power: totals.power,
        })
    }

    /// 把手上这件部件插进插槽。成功返回 `true`，由调用方扣掉一件。
    pub fn cabinet_put(&mut self, pos: BlockPos, slot: usize, stack: ItemStack) -> bool {
        let Some(p) = self.dim.simulation.edit(mw_mod_vault::VAULT_ID) else {
            return false;
        };
        if stack.count == 0 {
            return false;
        }
        let key = p.base.items.get(stack.item).key.clone();
        p.vault
            .as_mut()
            .is_some_and(|net| net.cabinet_insert(pos, slot, &key))
    }

    /// 拆空一个插槽，返回拆下的部件，交给调用方放进背包。
    pub fn cabinet_take(&mut self, pos: BlockPos, slot: usize) -> Vec<ItemStack> {
        let Some(p) = self.dim.simulation.edit(mw_mod_vault::VAULT_ID) else {
            return Vec::new();
        };
        let items = &p.base.items;
        p.vault
            .as_mut()
            .map_or_else(Vec::new, |net| net.cabinet_take(pos, slot, items))
    }

    /// 背包放不下的部件退回待取队列。
    pub fn cabinet_park(&mut self, left: Vec<ItemStack>) {
        let Some(p) = self.dim.simulation.edit(mw_mod_vault::VAULT_ID) else {
            return;
        };
        let items = &p.base.items;
        if let Some(net) = p.vault.as_mut() {
            net.park_disks(items, left);
        }
    }
}
