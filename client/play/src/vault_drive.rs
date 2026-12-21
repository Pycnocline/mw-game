//! 磁盘驱动器窗口的游戏入口：按盘架位置读盘位、取出一张盘、把一张盘插进指定空位。
//!
//! 盘的内容随盘物品走（见 `vault_disks`），这里只在盘架与物品之间搬运，不改库网规则。

use crate::game::VoxelGame;
use crate::vault_disks::{disk_stack, stack_disk};
use mw_items::ItemStack;
use mw_vault::media::Medium;
use mw_vault_site::SLOTS;
use mw_world::BlockPos;

/// 驱动器窗口里的一个盘位。物品盘按件，流体盘按毫升。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DriveSlot {
    /// 盘物品编号，界面据此画图标。
    pub item: u32,
    pub name: String,
    pub used: u64,
    pub cap: u64,
    pub fluid: bool,
}

impl VoxelGame {
    /// 盘架当前的盘位（固定 [`SLOTS`] 个）。这个位置不是盘架或库网未启用时为 `None`。
    pub fn drive_slots(&mut self, rack: BlockPos) -> Option<Vec<Option<DriveSlot>>> {
        let p = self.dim.simulation.edit(mw_mod_vault::VAULT_ID)?;
        let items = &p.base.items;
        let net = p.vault.as_mut()?;
        if !net.is_rack(rack) {
            return None;
        }
        Some(
            (0..SLOTS)
                .map(|i| {
                    let disk = net.stored().disk(rack, i)?;
                    let stack = disk_stack(items, disk)?;
                    Some(DriveSlot {
                        item: stack.item.0,
                        name: crate::i18n::item_def_name(items.get(stack.item)),
                        used: disk.used(),
                        cap: disk.limits.total,
                        fluid: disk.medium == Medium::Fluid,
                    })
                })
                .collect(),
        )
    }

    /// 取出盘位里的盘，连同内容变成一件物品，交给调用方放进背包。
    pub fn drive_eject(&mut self, rack: BlockPos, slot: usize) -> Option<ItemStack> {
        let p = self.dim.simulation.edit(mw_mod_vault::VAULT_ID)?;
        let net = p.vault.as_mut()?;
        if !net.is_rack(rack) {
            return None;
        }
        let disk = net.racks().eject(rack, slot)?;
        match disk_stack(&p.base.items, &disk) {
            Some(s) => Some(s),
            // 盘对不上任何物品时放回原位，不丢内容。
            None => {
                let _ = net.racks().insert(rack, slot, disk);
                None
            }
        }
    }

    /// 把一件盘物品插进指定的空盘位。成功返回 `true`；不是盘、盘位被占或超范围时不动并返回 `false`。
    pub fn drive_insert(&mut self, rack: BlockPos, slot: usize, stack: ItemStack) -> bool {
        let Some(p) = self.dim.simulation.edit(mw_mod_vault::VAULT_ID) else {
            return false;
        };
        let items = &p.base.items;
        let Some(net) = p.vault.as_mut() else {
            return false;
        };
        if !net.is_rack(rack) || stack.count == 0 || net.stored().disk(rack, slot).is_some() {
            return false;
        }
        let Some(disk) = stack_disk(items, stack) else {
            return false;
        };
        net.racks().insert(rack, slot, disk).is_ok()
    }
}
