//! 箱子 v3 存稳定键和完整附加数据。两版旧槽先还原原表，再按键重映射。
use crate::chests::{Chest, Chests, CHEST_SLOTS};
use crate::container_codec::{len, slot, Reader};
use crate::container_legacy::Legacy;
use mw_items::ItemStack;
use mw_world::BlockPos;

pub(crate) const VERSION: u8 = 4;

pub(crate) fn encode(chests: &Chests) -> Result<Vec<u8>, String> {
    let records = records(chests)?;
    let mut out = vec![VERSION];
    out.extend(len(records.len())?);
    for (_, record) in records {
        out.extend(record);
    }
    Ok(out)
}

/// 逐箱编码；分页存档按坐标归页。
pub(crate) fn records(chests: &Chests) -> Result<Vec<(BlockPos, Vec<u8>)>, String> {
    let mut records = Vec::new();
    for (pos, shared) in chests.entries() {
        let mut out = Vec::new();
        for v in [pos.x, pos.y, pos.z] {
            out.extend(v.to_le_bytes());
        }
        let c = shared
            .read()
            .map_err(|_| format!("chests {pos:?} 异常中断"))?;
        if !(1..=1024).contains(&c.slots.len()) {
            return Err(format!("chests {pos:?} 格数不合理"));
        }
        out.extend(len(c.slots.len())?);
        let flag = if c.converting() {
            mw_mod_containers::CONVERT_FLAG
        } else {
            0
        };
        out.extend((c.cap.unwrap_or(0) | flag).to_le_bytes());
        for (i, s) in c.slots.iter().enumerate() {
            slot(&mut out, *s, &chests.items).map_err(|e| format!("chests {pos:?} 槽 {i}：{e}"))?;
        }
        records.push((*pos, out));
    }
    Ok(records)
}

/// 第一步只补格数，原编号和数量的字节不变。
pub(crate) fn v1_to_v2(bytes: &[u8]) -> Result<Vec<u8>, String> {
    let mut r = Reader(bytes);
    if r.take(1)? != [1] {
        return Err("旧箱版本不匹配".into());
    }
    let n = r.word()?;
    let mut out = vec![2];
    out.extend(n.to_le_bytes());
    for _ in 0..n {
        out.extend(r.take(12)?);
        out.extend((CHEST_SLOTS as u32).to_le_bytes());
        out.extend(r.take(CHEST_SLOTS * 8)?);
    }
    r.finish()?;
    Ok(out)
}

pub(crate) fn decode(
    bytes: &[u8],
    chests: &mut Chests,
    old: &mut Legacy<'_>,
) -> Result<(), String> {
    let mut r = Reader(bytes);
    let v = r.take(1)?[0];
    if !(2..=VERSION).contains(&v) {
        return Err(format!("不支持的版本 {v}"));
    }
    for _ in 0..r.word()? {
        let pos = r.pos()?;
        let slots = r.word()? as usize;
        // 版本 4 起带每格容量覆盖值（抽屉柜），0 为没有。
        // 最高位标记换算抽屉；单机读档后按方块重新装上换算规则。
        let cap = if v >= 4 {
            Some(r.word()? & !mw_mod_containers::CONVERT_FLAG).filter(|c| *c > 0)
        } else {
            None
        };
        if chests.entries().contains_key(&pos) {
            return Err(format!("重复位置 {pos:?}"));
        }
        if !(1..=1024).contains(&slots) || slots > r.0.len() / if v == 2 { 8 } else { 2 } {
            return Err(format!("{pos:?} 格数不合理或数据被截断"));
        }
        let mut chest = Chest::new(slots, chests.items.clone());
        chest.cap = cap;
        for (i, s) in chest.slots.iter_mut().enumerate() {
            let mut read = || -> Result<Option<ItemStack>, String> {
                if v >= 3 {
                    return r.slot(&chests.items, false);
                }
                let id = r.word()?;
                let count = r.word()?;
                if count == 0 {
                    return Ok(None);
                }
                let item = old
                    .resolve(id, &chests.items)
                    .map_err(|e| format!("旧编号 {id}：{e}"))?;
                Ok(Some(ItemStack::new(item, count)))
            };
            *s = read().map_err(|e| format!("{pos:?} 槽 {i}：{e}"))?;
        }
        chests.restore(pos, chest);
    }
    r.finish()
}
