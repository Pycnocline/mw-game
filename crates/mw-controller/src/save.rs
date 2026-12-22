//! 控制器的存档。程序存成固定写法的 Luau，物品集合不存，读档时重新判定。

use crate::Controller;
use mw_filter::Rule;
use mw_logistics::Stack;
use mw_world::BlockPos;

const VERSION: u8 = 1;

fn text(out: &mut Vec<u8>, s: &str) {
    out.extend((s.len() as u16).to_le_bytes());
    out.extend(s.as_bytes());
}

struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], String> {
        let (head, rest) = self.0.split_at_checked(n).ok_or("控制器存档被截断")?;
        self.0 = rest;
        Ok(head)
    }

    fn array<const N: usize>(&mut self) -> Result<[u8; N], String> {
        self.take(N)?.try_into().map_err(|_| "长度".to_owned())
    }

    fn u32(&mut self) -> Result<u32, String> {
        Ok(u32::from_le_bytes(self.array()?))
    }

    fn u64(&mut self) -> Result<u64, String> {
        Ok(u64::from_le_bytes(self.array()?))
    }

    fn text(&mut self) -> Result<&'a str, String> {
        let n = u16::from_le_bytes(self.array()?);
        std::str::from_utf8(self.take(usize::from(n))?).map_err(|_| "控制器存档不是文本".into())
    }
}

impl Controller {
    /// 编成规范的小端字节。
    pub fn save(&self) -> Vec<u8> {
        let mut out = vec![VERSION];
        text(&mut out, &mw_program::to_luau(&self.program));
        out.extend(self.clock.to_le_bytes());
        for at in &self.due {
            out.extend(at.to_le_bytes());
        }
        out.extend((self.labels.len() as u32).to_le_bytes());
        for (p, label) in &self.labels {
            for v in [p.x, p.y, p.z] {
                out.extend(v.to_le_bytes());
            }
            text(&mut out, label);
        }
        out.extend((self.held.len() as u32).to_le_bytes());
        for s in &self.held {
            out.extend(s.item.to_le_bytes());
            out.extend(s.count.to_le_bytes());
        }
        out
    }

    /// 读回 [`save`](Self::save) 的字节；`select` 与装程序时一样。
    pub fn load(bytes: &[u8], select: impl FnMut(&Rule) -> Vec<u32>) -> Result<Self, String> {
        let mut r = Reader(bytes);
        if r.array::<1>()?[0] != VERSION {
            return Err("控制器存档版本不认识".into());
        }
        let program = mw_program::from_luau(r.text()?)
            .map_err(|e| e.to_string())?
            .program;
        let mut out = Self::default();
        out.set_program(program, select)
            .map_err(|e| e.to_string())?;
        out.clock = r.u64()?;
        for at in &mut out.due {
            *at = r.u64()?;
        }
        for _ in 0..r.u32()? {
            let mut c = [0i32; 3];
            for v in &mut c {
                *v = i32::from_le_bytes(r.array()?);
            }
            let label = r.text()?.to_owned();
            if !out.set_label(BlockPos::new(c[0], c[1], c[2]), Some(label)) {
                return Err("控制器连的方块太多".into());
            }
        }
        for _ in 0..r.u32()? {
            let item = r.u32()?;
            let count = r.u32()?;
            out.held.push(Stack { item, count });
        }
        if !r.0.is_empty() {
            return Err("控制器存档有多余数据".into());
        }
        Ok(out)
    }
}
