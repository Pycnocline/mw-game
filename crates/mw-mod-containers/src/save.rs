//! `chests` 域 v4 字节编码，与客户端现行写法逐字节一致。
//!
//! 头为 `版本 u8、记录数 u32`，按坐标升序写记录：三个 `i32` 坐标、格数 `u32`（1 至 1024）、
//! 每格容量覆盖值 `u32`（0 为没有，抽屉柜用），再按索引写各槽（见 `wire`）。
//! 旧版槽依赖历史物品表，由宿主迁移后再交给本模块，这里只读 v4。

use crate::wire::{len, slot, Reader};
use crate::{Chest, Containers, MAX_SLOTS};

/// 当前写出的版本。
pub const VERSION: u8 = 4;

impl Containers {
    /// 编码全部容器。任何字段超限整批报错，不截断。
    pub fn encode(&self) -> Result<Vec<u8>, String> {
        let records = self.encode_records()?;
        let mut out = vec![VERSION];
        out.extend(len(records.len())?);
        for (_, record) in records {
            out.extend(record);
        }
        Ok(out)
    }

    /// 逐箱编码，按坐标升序；分页存档按坐标归页。
    #[allow(clippy::type_complexity)]
    pub fn encode_records(&self) -> Result<Vec<([i32; 3], Vec<u8>)>, String> {
        let mut records = Vec::new();
        for (pos, chest) in self.iter().filter(|(_, c)| !c.is_furnace()) {
            let mut out = Vec::new();
            for v in pos {
                out.extend(v.to_le_bytes());
            }
            if !(1..=MAX_SLOTS as usize).contains(&chest.slots.len()) {
                return Err(format!("chests {pos:?} 格数不合理"));
            }
            out.extend(len(chest.slots.len())?);
            out.extend(chest.slot_cap().unwrap_or(0).to_le_bytes());
            for (i, s) in chest.keyed().iter().enumerate() {
                slot(&mut out, s).map_err(|e| format!("chests {pos:?} 槽 {i}：{e}"))?;
            }
            records.push((*pos, out));
        }
        Ok(records)
    }

    /// 解码 v4，物品名在本表找不到、数据乱序、重复坐标、截断或多余字节都报错。
    pub fn decode(
        bytes: &[u8],
        items: std::sync::Arc<mw_items::ItemRegistry>,
    ) -> Result<Self, String> {
        let mut r = Reader(bytes);
        let v = r.take(1)?[0];
        if v != VERSION {
            return Err(format!("不支持的版本 {v}"));
        }
        let mut out = Containers::new(items);
        for _ in 0..r.word()? {
            let pos = r.pos()?;
            let n = r.word()?;
            let cap = r.word()?;
            if out.contains(pos) {
                return Err(format!("重复位置 {pos:?}"));
            }
            if !(1..=MAX_SLOTS).contains(&n) || n as usize > r.0.len() / 2 {
                return Err(format!("{pos:?} 格数不合理或数据被截断"));
            }
            let mut chest = Chest::new(n as usize, out.items().clone()).with_slot_cap(Some(cap));
            for i in 0..n as usize {
                let read = r.slot().map_err(|e| format!("{pos:?} 槽 {i}：{e}"))?;
                let Some((key, count)) = read else { continue };
                let stack = out
                    .stack_of(&key, count)
                    .ok_or_else(|| format!("{pos:?} 槽 {i}：当前物品表没有 {}", key.item))?;
                chest.slots[i] = Some(stack);
            }
            out.restore(pos, chest);
        }
        r.finish()?;
        Ok(out)
    }
}
