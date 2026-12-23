//! 玩家物品的稳定编码。核对每套背包自己的扩容配置，不改世界物品表的全局堆叠倍数。

use mw_items::expand::{STRAP_SLOTS, UPGRADE_SLOTS};
use mw_items::player::{GRID_SLOTS, HOTBAR, PLAYER_SLOTS};
use mw_items::{Cursor, Expand, Inventory, ItemData, ItemRegistry, ItemStack, PlayerInv};
use mw_save::{Reader, Writer};
use std::collections::BTreeSet;

const MAX_SLOTS: usize = 1024;
const MAX_FIELDS: usize = 1024;

fn inventories(p: &PlayerInv) -> [&Inventory; 6] {
    [&p.inv, &p.upgrades, &p.back, &p.pack, &p.off, &p.trinkets]
}

pub(crate) fn validate(reg: &ItemRegistry, p: &PlayerInv) -> Result<(), String> {
    if p.upgrades.len() != UPGRADE_SLOTS
        || p.back.len() != 1
        || p.off.len() != 1
        || p.trinkets.len() != mw_items::player_trinkets::TRINKET_SLOTS
        || p.armor.len() != mw_items::armor::ARMOR_SLOTS
        || p.selected >= HOTBAR
        || p.locked.len() > MAX_SLOTS
        || inventories(p).iter().any(|inv| inv.len() > MAX_SLOTS)
        || p.grid.len() != GRID_SLOTS
    {
        return Err("背包格数或手持索引无效".into());
    }
    let mut locked = BTreeSet::new();
    if p.locked
        .iter()
        .any(|&i| i >= p.inv.len() || !locked.insert(i))
    {
        return Err("锁定格越界或重复".into());
    }
    let stacks = || {
        inventories(p)
            .into_iter()
            .flat_map(|inv| inv.slots().iter().flatten().copied())
            .chain(p.grid.slots().iter().flatten().copied())
            .chain(p.armor.slots().iter().flatten().copied())
            .chain(p.cursor.held())
    };
    if stacks().any(|s| s.item.0 as usize >= reg.len()) {
        return Err("未登记的物品编号".into());
    }

    let (mut capacity, mut factor) = (PLAYER_SLOTS, 1_u32);
    for (i, slot) in p.upgrades.slots().iter().enumerate() {
        let Some(stack) = slot else { continue };
        match (reg.get(stack.item).expand, i < STRAP_SLOTS) {
            (Some(Expand::Strap { slots }), true) => {
                capacity = capacity.checked_add(slots).ok_or("扩容格数溢出")?;
            }
            (Some(Expand::Core { factor: n }), false) => {
                factor = factor.checked_mul(n.max(1)).ok_or("堆叠倍数溢出")?;
            }
            _ => return Err("升级槽与部件不符".into()),
        }
    }
    if p.back.get(0).is_some_and(|s| !p.back_allows(reg, s.item))
        || p.pack
            .slots()
            .iter()
            .flatten()
            .any(|s| !p.pack_allows(reg, s.item))
        || p.inv.len() != capacity
        || p.pack.len() != p.pack_slots(reg)
    {
        return Err("扩容部件与背包不符".into());
    }
    for stack in stacks() {
        let base = reg.get(stack.item).max_stack;
        let max = if base == 1 {
            1
        } else {
            base.checked_mul(factor).ok_or("堆叠上限溢出")?
        };
        if stack.count == 0 || stack.count > max {
            return Err("物品数量无效".into());
        }
    }
    Ok(())
}

pub(crate) fn write_stack(
    w: &mut Writer,
    reg: &ItemRegistry,
    stack: Option<ItemStack>,
    remaining: &mut usize,
) -> Result<(), String> {
    let Some(stack) = stack else {
        w.str("");
        return Ok(());
    };
    let key = &reg.get(stack.item).key;
    if key.is_empty() || key.len() > u16::MAX as usize {
        return Err("物品键长度无效".into());
    }
    *remaining = remaining.checked_sub(key.len()).ok_or("玩家数据超限")?;
    w.str(key).u32(stack.count);
    let Some(handle) = stack.data else {
        w.u32(0);
        return Ok(());
    };
    let fields = reg.try_item_data(handle).ok_or("无效的物品数据句柄")?;
    if fields.len() > MAX_FIELDS {
        return Err("物品附加数据项数超限".into());
    }
    w.u32(fields.len() as u32);
    for (key, value) in fields.iter() {
        if key.len() > u16::MAX as usize {
            return Err("附加数据键过长".into());
        }
        *remaining = remaining
            .checked_sub(8 + key.len() + value.len())
            .ok_or("玩家数据超限")?;
        w.str(key).bytes(value);
    }
    Ok(())
}

pub(crate) fn write(
    w: &mut Writer,
    reg: &ItemRegistry,
    p: &PlayerInv,
    remaining: &mut usize,
) -> Result<(), String> {
    validate(reg, p)?;
    w.u32(p.selected as u32).u32(p.locked.len() as u32);
    for &i in &p.locked {
        w.u32(i as u32);
    }
    for inv in inventories(p) {
        w.u32(inv.len() as u32);
        for slot in inv.slots() {
            write_stack(w, reg, *slot, remaining)?;
        }
    }
    write_stack(w, reg, p.cursor.held(), remaining)
}

pub(crate) fn read_stack(
    r: &mut Reader<'_>,
    reg: &ItemRegistry,
) -> Result<Option<ItemStack>, String> {
    let key = r.str()?;
    if key.is_empty() {
        return Ok(None);
    }
    if key.len() > u16::MAX as usize {
        return Err("物品键过长".into());
    }
    let item = reg.id(key).ok_or("未知的物品键")?;
    let count = r.u32()?;
    let fields = r.u32()? as usize;
    if count == 0 || fields > MAX_FIELDS {
        return Err("无效物品堆或附加数据项过多".into());
    }
    let mut data = ItemData::new();
    for _ in 0..fields {
        let key = r.str()?;
        if key.len() > u16::MAX as usize
            || data
                .last_key_value()
                .is_some_and(|(last, _)| last.as_str() >= key)
        {
            return Err("附加数据键过长、重复或乱序".into());
        }
        data.insert(key.to_owned(), r.bytes()?.to_owned());
    }
    Ok(Some(ItemStack {
        item,
        count,
        data: reg.intern_data(data),
    }))
}

fn read_len(r: &mut Reader<'_>) -> Result<usize, String> {
    let len = r.u32()? as usize;
    if len > MAX_SLOTS {
        return Err("背包格数超限".into());
    }
    Ok(len)
}

pub(crate) fn read(r: &mut Reader<'_>, reg: &ItemRegistry) -> Result<PlayerInv, String> {
    let selected = r.u32()? as usize;
    let mut locked = Vec::new();
    for _ in 0..read_len(r)? {
        locked.push(r.u32()? as usize);
    }
    let mut inventory = || -> Result<Inventory, String> {
        let mut inv = Inventory::new(read_len(r)?);
        for i in 0..inv.len() {
            inv.set(i, read_stack(r, reg)?);
        }
        Ok(inv)
    };
    let p = PlayerInv {
        selected,
        locked,
        inv: inventory()?,
        upgrades: inventory()?,
        back: inventory()?,
        pack: inventory()?,
        off: inventory()?,
        trinkets: inventory()?,
        cursor: Cursor(read_stack(r, reg)?),
        grid: Inventory::new(mw_items::player::GRID_SLOTS),
        armor: Inventory::new(mw_items::armor::ARMOR_SLOTS),
    };
    validate(reg, &p)?;
    Ok(p)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ambiguous_or_unbounded_fields_are_rejected_before_registration() {
        let reg = ItemRegistry::from_json(
            r#"{"items":[{"key":"stone","name":"石","category":"material"}]}"#,
        )
        .unwrap();
        for keys in [["a", "a"], ["z", "a"]] {
            let mut w = Writer::new();
            w.str("stone").u32(1).u32(2);
            for key in keys {
                w.str(key).bytes(&[1, 2]);
            }
            assert!(read_stack(&mut Reader::new(&w.finish()), &reg).is_err());
        }
        for count in [1025, u32::MAX] {
            let mut w = Writer::new();
            w.str("stone").u32(1).u32(count);
            assert!(read_stack(&mut Reader::new(&w.finish()), &reg).is_err());
            assert!(read_len(&mut Reader::new(&count.to_le_bytes())).is_err());
        }
    }
}
