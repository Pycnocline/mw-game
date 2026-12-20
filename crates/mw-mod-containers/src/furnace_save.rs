//! `furnaces` v2 字节编码，与客户端现行写法逐字节一致。
//!
//! 头为 `版本 u8、记录数 u32`，按坐标升序写记录：三个 `i32` 坐标、四个 `u64` 时钟
//! （燃料剩余、燃料初始、进度、总耗时）、配方名文本（空即空闲）、四个槽（见 `wire`）。
//! v1 的槽依赖历史物品表，由宿主迁移成 v2 后再交给本模块，这里只读 v2。

use crate::wire::{len, slot, text, Reader};
use crate::{Burn, Chest, Containers, FURNACE_SLOTS};

/// 当前写出的版本。
pub const FURNACES_VERSION: u8 = 2;

impl Containers {
    /// 编码全部熔炉。任何字段超限整批报错，不截断。
    pub fn encode_furnaces(&self) -> Result<Vec<u8>, String> {
        let all: Vec<_> = self.iter().filter(|(_, c)| c.is_furnace()).collect();
        let mut out = vec![FURNACES_VERSION];
        out.extend(len(all.len())?);
        for (pos, chest) in all {
            for v in pos {
                out.extend(v.to_le_bytes());
            }
            let burn = chest.burn().cloned().unwrap_or_default();
            for t in [
                burn.fuel_left_ms,
                burn.fuel_max_ms,
                burn.progress_ms,
                burn.duration_ms,
            ] {
                out.extend(t.to_le_bytes());
            }
            text(&mut out, burn.recipe.as_deref().unwrap_or(""), "配方名")
                .map_err(|e| format!("furnaces {pos:?}：{e}"))?;
            if chest.slots().len() != FURNACE_SLOTS {
                return Err(format!("furnaces {pos:?} 格数不是 {FURNACE_SLOTS}"));
            }
            for (i, s) in chest.keyed().iter().enumerate() {
                slot(&mut out, s).map_err(|e| format!("furnaces {pos:?} 槽 {i}：{e}"))?;
            }
        }
        Ok(out)
    }

    /// 解码 v2 并装入本状态。物品名在本表找不到、与已有容器重复坐标、截断或多余字节都报错；
    /// 出错时本状态保持原样。
    pub fn decode_furnaces(&mut self, bytes: &[u8]) -> Result<(), String> {
        let mut r = Reader(bytes);
        let v = r.take(1)?[0];
        if v != FURNACES_VERSION {
            return Err(format!("不支持的版本 {v}"));
        }
        let mut read: Vec<([i32; 3], Chest)> = Vec::new();
        for _ in 0..r.word()? {
            let pos = r.pos()?;
            if self.contains(pos) || read.iter().any(|(p, _)| *p == pos) {
                return Err(format!("重复位置 {pos:?}"));
            }
            let burn = Burn {
                fuel_left_ms: r.time()?,
                fuel_max_ms: r.time()?,
                progress_ms: r.time()?,
                duration_ms: r.time()?,
                recipe: Some(r.text()?.to_owned()).filter(|n| !n.is_empty()),
            };
            let mut slots = Vec::with_capacity(FURNACE_SLOTS);
            for i in 0..FURNACE_SLOTS {
                let cell = r.slot().map_err(|e| format!("{pos:?} 槽 {i}：{e}"))?;
                slots.push(match cell {
                    None => None,
                    Some((key, count)) => {
                        Some(self.stack_of(&key, count).ok_or_else(|| {
                            format!("{pos:?} 槽 {i}：当前物品表没有 {}", key.item)
                        })?)
                    }
                });
            }
            read.push((pos, Chest::furnace(slots, burn, self.items().clone())));
        }
        r.finish()?;
        for (pos, chest) in read {
            self.restore(pos, chest);
        }
        Ok(())
    }
}
