//! 暂存差量：按序的已核对操作，可编码。

use crate::{FactoryOp, Kind};
use mw_runtime::action::Stage;

/// 一条已核对的操作与它的实际件数。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Applied {
    /// 原操作，`n` 已改成实际件数。
    pub op: FactoryOp,
}

/// 工厂域的暂存差量。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FactoryStage {
    pub(crate) ops: Vec<Applied>,
}

impl FactoryStage {
    /// 按序的全部操作。
    pub fn ops(&self) -> &[Applied] {
        &self.ops
    }

    /// 本差量里对同一机器、同一物品、同一种类已暂存的件数合计。
    pub fn staged(&self, kind: Kind, pos: [i32; 3], item: &str) -> u32 {
        self.ops
            .iter()
            .filter(|a| a.op.kind == kind && a.op.pos == pos && a.op.item == item)
            .fold(0u32, |sum, a| sum.saturating_add(a.op.n))
    }
}

const VERSION: u8 = 1;

impl Stage for FactoryStage {
    fn is_empty(&self) -> bool {
        self.ops.is_empty()
    }

    fn encode(&self) -> Vec<u8> {
        let mut out = vec![VERSION];
        out.extend((self.ops.len() as u32).to_le_bytes());
        for a in &self.ops {
            out.push(a.op.kind.code());
            for v in a.op.pos {
                out.extend(v.to_le_bytes());
            }
            let name = a.op.item.as_bytes();
            out.extend((name.len() as u16).to_le_bytes());
            out.extend(name);
            out.extend(a.op.n.to_le_bytes());
        }
        out
    }

    fn decode(bytes: &[u8]) -> Result<Self, String> {
        let mut r = Cursor(bytes);
        if r.take(1)?[0] != VERSION {
            return Err("不支持的工厂差量版本".into());
        }
        let count = r.u32()? as usize;
        if count > bytes.len() {
            return Err("工厂差量条数超出数据长度".into());
        }
        let mut ops = Vec::with_capacity(count);
        for _ in 0..count {
            let kind = Kind::from_code(r.take(1)?[0]).ok_or("未知的工厂操作种类")?;
            let pos = [r.i32()?, r.i32()?, r.i32()?];
            let len = u16::from_le_bytes(r.take(2)?.try_into().map_err(|_| "长度")?) as usize;
            let item = String::from_utf8(r.take(len)?.to_vec()).map_err(|_| "物品名不是文本")?;
            let n = r.u32()?;
            ops.push(Applied {
                op: FactoryOp { kind, pos, item, n },
            });
        }
        if !r.0.is_empty() {
            return Err("工厂差量有多余数据".into());
        }
        Ok(Self { ops })
    }
}

struct Cursor<'a>(&'a [u8]);

impl<'a> Cursor<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], String> {
        if self.0.len() < n {
            return Err("工厂差量被截断".into());
        }
        let (head, rest) = self.0.split_at(n);
        self.0 = rest;
        Ok(head)
    }

    fn u32(&mut self) -> Result<u32, String> {
        Ok(u32::from_le_bytes(
            self.take(4)?.try_into().map_err(|_| "长度")?,
        ))
    }

    fn i32(&mut self) -> Result<i32, String> {
        Ok(i32::from_le_bytes(
            self.take(4)?.try_into().map_err(|_| "长度")?,
        ))
    }
}
