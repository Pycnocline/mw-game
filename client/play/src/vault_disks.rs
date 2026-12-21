//! 盘和盘架在世界里的往来：盘作为物品携带内容，插进盘架、从盘架取出，拆盘架时盘回到背包。
//!
//! 盘的内容放在物品附加数据的 [`DISK_ENTRY`] 键下，没有这一键的盘是全新的空盘。

use crate::vault::{disk_for, VaultNet};
use mw_items::{ItemId, ItemRegistry, ItemStack};
use mw_save::{Reader, StateStore, Writer};
use mw_vault::media::{disk_limits, Medium, Store};
use mw_vault::Key;
use mw_vault_site::{decode_disk, encode_disk};
use mw_world::{BlockAccess, BlockPos};

const RETURNED: &str = "vault-returned";

/// 兼容旧调用方的背包物品。现场交接时保留盘的真实内容，避免携带另一份物品表的临时句柄。
pub(crate) enum Pending {
    Stack(ItemStack),
    Disk(Store),
}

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
        self.suspects.mark_all();
        self.reap_loaded(items, |_| true)
    }

    pub(crate) fn reap_loaded(
        &mut self,
        items: &ItemRegistry,
        loaded: impl Fn(BlockPos) -> bool,
    ) -> Vec<ItemStack> {
        for pos in self.take_suspects() {
            // 没载入的位置先不动，等区块载入事件再核对。
            if loaded(pos) && !self.is_rack(pos) {
                self.pending_disks(pos);
            }
        }
        std::mem::take(&mut self.pending)
            .into_iter()
            .filter_map(|d| match d {
                Pending::Stack(s) => Some(s),
                Pending::Disk(d) => disk_stack(items, &d),
            })
            .collect()
    }

    fn pending_disks(&mut self, pos: BlockPos) {
        let disks = self.take_rack(pos);
        self.pending.extend(disks.into_iter().map(Pending::Disk));
    }

    fn park_disks(&mut self, items: &ItemRegistry, left: Vec<ItemStack>) {
        self.pending.extend(
            left.into_iter()
                .filter_map(|s| stack_disk(items, s).map(Pending::Disk)),
        );
    }

    pub(crate) fn save_pending(
        &self,
        items: &ItemRegistry,
        store: &mut dyn StateStore,
    ) -> Result<(), String> {
        let mut w = Writer::new();
        w.u32(1).u32(self.pending.len() as u32);
        for disk in &self.pending {
            let from_stack;
            let d = match disk {
                Pending::Stack(s) => {
                    from_stack = stack_disk(items, *s).ok_or("未知盘物品")?;
                    &from_stack
                }
                Pending::Disk(d) => d,
            };
            w.bytes(&encode_disk(d, &name_of(items)));
        }
        store
            .write_state(RETURNED, &w.finish())
            .map_err(|e| e.to_string())
    }

    pub(crate) fn load_pending(
        &mut self,
        items: &ItemRegistry,
        store: &mut dyn StateStore,
    ) -> Result<(), String> {
        let Some(bytes) = store.read_state(RETURNED).map_err(|e| e.to_string())? else {
            return Ok(());
        };
        let mut r = Reader::new(&bytes);
        if r.u32()? != 1 {
            return Err("未知退盘存档版本".into());
        }
        let mut loaded = Vec::new();
        for _ in 0..r.u32()? {
            let (d, missing) = decode_disk(r.bytes()?, &|n| items.id(n).map(|i| i.0))?;
            if missing != 0 || item_key(&d).and_then(|key| items.id(&key)).is_none() {
                return Err("退盘含未登记内容".into());
            }
            loaded.push(Pending::Disk(d));
        }
        if !r.is_empty() {
            return Err("退盘存档含多余数据".into());
        }
        self.pending = loaded;
        Ok(())
    }

    /// 放不下的盘退回待取队列，下一帧再试。
    pub fn park(&mut self, left: Vec<ItemStack>) {
        self.pending.extend(left.into_iter().map(Pending::Stack));
    }
}

impl crate::production::Frame<'_> {
    /// 每帧的盘处理：先把上次没放下和刚拆出的盘给玩家，再处理本帧对盘架和封存口的右键。
    pub(crate) fn disk_round(
        &mut self,
        vault: &mut VaultNet,
        s: &mut crate::survival::Survival<'_>,
        action: Option<mw_player::UseAction>,
        target: Option<mw_player::Hit>,
        pressed: bool,
    ) -> Option<String> {
        let mut disks = vault.reap_loaded(s.items, |p| self.streamer.world().block(p).is_some());
        let cards = crate::vault::pattern::reap_cards(vault, s.items, self.streamer.world());
        disks.extend(cards);
        let left = s.give_all(disks);
        vault.park_disks(s.items, left);
        let on_block = match action {
            Some(mw_player::UseAction::Use(c)) => Some(BlockPos::new(c.x, c.y, c.z)),
            _ => None,
        };
        let tool = target
            .filter(|_| pressed)
            .map(|h| BlockPos::new(h.cell.x, h.cell.y, h.cell.z));
        let from_block = on_block.and_then(|at| {
            rack_use(vault, s, at).or_else(|| {
                crate::vault_region::region_use(self.streamer.world_mut(), self.registry, s, at)
            })
        });
        from_block.or_else(|| self.tool_round(vault, s, tool?))
    }
}

/// 玩家右键盘架：插盘、取盘并给出提示。手持的盘在插入后扣一张（创造模式不扣）。
fn rack_use(
    vault: &mut VaultNet,
    s: &mut crate::survival::Survival<'_>,
    pos: BlockPos,
) -> Option<String> {
    // 空手右键开驱动器窗口，取盘在窗口里做，这里不再直接弹出最后一张。
    let held = s.inv.held()?;
    match vault.use_rack(pos, Some(held), s.items) {
        RackUse::Nothing => None,
        RackUse::Full => Some(crate::i18n::tr("play.vault.rack_full")),
        RackUse::Inserted => {
            if s.mode == crate::survival::Mode::Survival {
                s.inv.inv.take_from(s.inv.selected, 1);
            }
            Some(crate::i18n::tr("play.vault.disk_inserted"))
        }
        RackUse::Ejected(stack) => {
            let left = s.give_all([stack]);
            vault.park_disks(s.items, left);
            Some(crate::i18n::tr("play.vault.disk_ejected"))
        }
    }
}
