//! 盘和盘架在世界里的往来：盘作为物品携带内容，插进盘架、从盘架取出，拆盘架时盘回到背包。
//!
//! 盘的内容放在物品附加数据的 [`DISK_ENTRY`] 键下，没有这一键的盘是全新的空盘。

use crate::vault::{disk_for, VaultNet};
use mw_items::{ItemId, ItemRegistry, ItemStack};
use mw_vault::media::{disk_limits, Medium, Store};
use mw_vault::Key;
use mw_vault_site::{decode_disk, encode_disk};
use mw_world::BlockPos;

/// 盘内容在物品附加数据里的键名。
pub const DISK_ENTRY: &str = "vault.disk";

fn name_of(items: &ItemRegistry) -> impl Fn(Key) -> Option<String> + '_ {
    move |k| ((k as usize) < items.len()).then(|| items.get(ItemId(k)).key.clone())
}

/// 盘对应的物品标识，按介质和上限推出级别。
fn item_key(disk: &Store) -> Option<String> {
    let tier = (1..=4).find(|&t| disk_limits(disk.medium, t) == Some(disk.limits))?;
    Some(match disk.medium {
        Medium::Item => format!("vault_disk_{tier}"),
        Medium::Fluid => format!("vault_disk_fluid_{tier}"),
    })
}

/// 把盘变成带内容的物品。盘的级别对不上任何物品时返回 `None`。
pub fn disk_stack(items: &ItemRegistry, disk: &Store) -> Option<ItemStack> {
    let id = items.id(&item_key(disk)?)?;
    let bytes = encode_disk(disk, &name_of(items));
    Some(items.with_entry(ItemStack::new(id, 1), DISK_ENTRY, Some(bytes)))
}

/// 物品里的盘。没有内容的盘物品给全新的空盘，不是盘的物品给 `None`。
pub fn stack_disk(items: &ItemRegistry, stack: ItemStack) -> Option<Store> {
    let fresh = disk_for(&items.get(stack.item).key)?;
    let Some(bytes) = items.entry(stack, DISK_ENTRY) else {
        return Some(fresh);
    };
    let key_of = |n: &str| items.id(n).map(|i| i.0);
    match decode_disk(&bytes, &key_of) {
        Ok((disk, dropped)) => {
            if dropped > 0 {
                eprintln!("盘里有 {dropped} 项物品当前不存在，已丢弃");
            }
            Some(disk)
        }
        Err(e) => {
            eprintln!("盘的内容读不出，按空盘处理：{e}");
            Some(fresh)
        }
    }
}

/// 对盘架右键的结果。
#[derive(Debug, PartialEq, Eq)]
pub enum RackUse {
    /// 手上的盘插进了盘架，手上少一张。
    Inserted,
    /// 盘架里取出一张盘。
    Ejected(ItemStack),
    /// 盘架已满。
    Full,
    /// 这里没有可做的事。
    Nothing,
}

impl VaultNet {
    /// 这个位置是不是盘架。
    pub fn is_rack(&self, pos: BlockPos) -> bool {
        use mw_vault::channels::DeviceKind;
        use mw_vault_site::Role;
        matches!(
            self.site().role_at(pos),
            Some(Role::Device(DeviceKind::Rack))
        )
    }

    /// 右键盘架：手持盘就插入，空手就取出最后一张盘。插入时手上的盘由调用方扣除。
    pub fn use_rack(
        &mut self,
        pos: BlockPos,
        held: Option<ItemStack>,
        items: &ItemRegistry,
    ) -> RackUse {
        if !self.is_rack(pos) {
            return RackUse::Nothing;
        }
        match held {
            None => match self.racks().eject_last(pos) {
                Some(d) => disk_stack(items, &d).map_or(RackUse::Nothing, RackUse::Ejected),
                None => RackUse::Nothing,
            },
            Some(h) => match stack_disk(items, h) {
                None => RackUse::Nothing,
                Some(d) => match self.racks().insert_first(pos, d) {
                    Ok(_) => RackUse::Inserted,
                    Err(_) => RackUse::Full,
                },
            },
        }
    }

    /// 盘架被拆掉后，把里面的盘收成物品，连同上次没放下的一起返回。
    pub fn reap(&mut self, items: &ItemRegistry) -> Vec<ItemStack> {
        for pos in self.racks().positions() {
            if self.is_rack(pos) {
                continue;
            }
            for d in self.racks().take_all(pos) {
                match disk_stack(items, &d) {
                    Some(s) => self.pending.push(s),
                    None => eprintln!("盘的级别没有对应物品，已丢弃"),
                }
            }
        }
        std::mem::take(&mut self.pending)
    }

    /// 放不下的盘退回待取队列，下一帧再试。
    pub fn park(&mut self, left: Vec<ItemStack>) {
        self.pending.extend(left);
    }
}

impl crate::game::VoxelGame {
    /// 每帧的盘处理：先把上次没放下和刚拆出的盘给玩家，再处理本帧对盘架和封存口的右键。
    pub(crate) fn disk_round(
        &mut self,
        s: &mut crate::survival::Survival<'_>,
        action: Option<mw_player::UseAction>,
        target: Option<mw_player::Hit>,
        pressed: bool,
    ) -> Option<String> {
        let disks = self.vault.reap(s.items);
        let left = s.give_all(disks);
        self.vault.park(left);
        let on_block = match action {
            Some(mw_player::UseAction::Use(c)) => Some(BlockPos::new(c.x, c.y, c.z)),
            _ => None,
        };
        let tool = target
            .filter(|_| pressed)
            .map(|h| BlockPos::new(h.cell.x, h.cell.y, h.cell.z));
        let from_block = on_block.and_then(|at| {
            rack_use(&mut self.vault, s, at).or_else(|| {
                crate::vault_region::region_use(self.streamer.world_mut(), &*self.registry, s, at)
            })
        });
        from_block.or_else(|| self.tool_round(s, tool?))
    }
}

/// 玩家右键盘架：插盘、取盘并给出提示。手持的盘在插入后扣一张（创造模式不扣）。
fn rack_use(
    vault: &mut VaultNet,
    s: &mut crate::survival::Survival<'_>,
    pos: BlockPos,
) -> Option<String> {
    let held = s.inv.held();
    match vault.use_rack(pos, held, s.items) {
        RackUse::Nothing => None,
        RackUse::Full => Some("盘架已满".to_string()),
        RackUse::Inserted => {
            if s.mode == crate::survival::Mode::Survival {
                s.inv.inv.take_from(s.inv.selected, 1);
            }
            Some("盘已插入".to_string())
        }
        RackUse::Ejected(stack) => {
            let left = s.give_all([stack]);
            vault.park(left);
            Some("取出一张盘".to_string())
        }
    }
}
