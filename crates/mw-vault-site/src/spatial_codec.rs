//! 封存件的字节编码：版本、边长、名称表，格子按连续相同值压成游程。

use crate::spatial::Capsule;

const VERSION: u8 = 1;

impl Capsule {
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut o = vec![VERSION, self.edge as u8];
        o.extend_from_slice(&(self.names.len() as u16).to_le_bytes());
        for n in &self.names {
            o.extend_from_slice(&(n.len() as u16).to_le_bytes());
            o.extend_from_slice(n.as_bytes());
        }
        let mut i = 0;
        while i < self.cells.len() {
            let v = self.cells[i];
            let run = self.cells[i..].iter().take_while(|&&c| c == v).count();
            o.extend_from_slice(&(run as u32).to_le_bytes());
            o.extend_from_slice(&v.to_le_bytes());
            i += run;
        }
        o
    }

    pub fn from_bytes(bytes: &[u8]) -> Result<Capsule, String> {
        let mut r = bytes;
        let mut take = |n: usize| -> Result<&[u8], String> {
            if r.len() < n {
                return Err("封存件数据被截断".into());
            }
            let (a, b) = r.split_at(n);
            r = b;
            Ok(a)
        };
        let head = take(2)?;
        if head[0] != VERSION {
            return Err("封存件版本不认识".into());
        }
        let edge = u32::from(head[1]);
        let count = u16::from_le_bytes(take(2)?.try_into().unwrap());
        let mut names = Vec::new();
        for _ in 0..count {
            let n = usize::from(u16::from_le_bytes(take(2)?.try_into().unwrap()));
            let s = std::str::from_utf8(take(n)?).map_err(|_| "名称不是文本")?;
            names.push(s.to_string());
        }
        let total = (edge * edge * edge) as usize;
        let mut cells = Vec::with_capacity(total);
        while cells.len() < total {
            let run = u32::from_le_bytes(take(4)?.try_into().unwrap()) as usize;
            let v = u16::from_le_bytes(take(2)?.try_into().unwrap());
            if run == 0 || cells.len() + run > total || usize::from(v) > names.len() {
                return Err("封存件格子数据不合法".into());
            }
            cells.resize(cells.len() + run, v);
        }
        Ok(Capsule { edge, names, cells })
    }
}
