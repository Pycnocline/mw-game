//! 树叶段的编码：待枯萎队列一段，摆放的树叶一段；空的段不写。

use crate::cells::Pos;
use crate::leaves::{LeafEntry, LeafQueue};
use mw_runtime::{Reader, Writer};

/// 待枯萎树叶段的标记字节（与流体类别编号不冲突）。
pub(crate) const LEAVES_TAG: u8 = 0xFE;
/// 摆放的树叶段的标记字节。
pub(crate) const PLACED_TAG: u8 = 0xFD;

fn ordered(prev: &mut Option<Pos>, r: &mut Reader) -> Result<Pos, String> {
    let p = [r.i32()?, r.i32()?, r.i32()?];
    if prev.is_some_and(|q| q >= p) {
        return Err("树叶格未严格升序".into());
    }
    *prev = Some(p);
    Ok(p)
}

impl LeafQueue {
    pub(crate) fn encode(&self, w: &mut Writer) {
        if !self.entries.is_empty() {
            w.u8(LEAVES_TAG).u32(self.entries.len() as u32);
            for (p, e) in &self.entries {
                w.i32(p[0])
                    .i32(p[1])
                    .i32(p[2])
                    .u64(e.due_step)
                    .u8(u8::from(e.scheduled));
            }
        }
        if !self.placed.is_empty() {
            w.u8(PLACED_TAG).u32(self.placed.len() as u32);
            for p in &self.placed {
                w.i32(p[0]).i32(p[1]).i32(p[2]);
            }
        }
    }

    /// 读一段，`tag` 已经读掉。
    pub(crate) fn decode_section(&mut self, tag: u8, r: &mut Reader) -> Result<(), String> {
        let n = r.u32()?;
        let mut prev = None;
        for _ in 0..n {
            let p = ordered(&mut prev, r)?;
            if tag == PLACED_TAG {
                self.placed.insert(p);
                continue;
            }
            let due_step = r.u64()?;
            let scheduled = match r.u8()? {
                0 => false,
                1 => true,
                _ => return Err("待枯萎树叶标记无效".into()),
            };
            self.entries.insert(
                p,
                LeafEntry {
                    due_step,
                    scheduled,
                },
            );
        }
        Ok(())
    }
}
