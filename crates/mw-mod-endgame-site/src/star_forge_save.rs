//! 恒星熔炉的存档编码：版本号，再按控制器位置记每台的字节。

use mw_world::BlockPos;
use std::collections::BTreeMap;

const VERSION: u8 = 2;

#[derive(Default)]
pub(crate) struct Writer(pub Vec<u8>);

impl Writer {
    pub fn u64(&mut self, v: u64) {
        self.0.extend(v.to_le_bytes());
    }
}

pub(crate) struct Reader<'a>(pub &'a [u8]);

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], String> {
        if self.0.len() < n {
            return Err("恒星熔炉存档被截断".into());
        }
        let (head, tail) = self.0.split_at(n);
        self.0 = tail;
        Ok(head)
    }

    pub fn u64(&mut self) -> Result<u64, String> {
        Ok(u64::from_le_bytes(
            self.take(8)?.try_into().expect("八字节"),
        ))
    }
}

pub(crate) fn encode(all: &BTreeMap<BlockPos, Vec<u8>>) -> Vec<u8> {
    let mut w = Writer(vec![VERSION]);
    w.u64(all.len() as u64);
    for (pos, bytes) in all {
        for v in [pos.x, pos.y, pos.z] {
            w.u64(i64::from(v) as u64);
        }
        w.u64(bytes.len() as u64);
        w.0.extend(bytes);
    }
    w.0
}

pub(crate) fn decode(bytes: &[u8]) -> Result<BTreeMap<BlockPos, Vec<u8>>, String> {
    let mut r = Reader(bytes);
    if r.take(1)? != [VERSION] {
        return Err("未知的恒星熔炉存档版本".into());
    }
    let mut out = BTreeMap::new();
    for _ in 0..r.u64()? {
        let mut v = [0i32; 3];
        for c in &mut v {
            *c = r.u64()? as i64 as i32;
        }
        let len = r.u64()? as usize;
        let row = r.take(len)?.to_vec();
        out.insert(BlockPos::new(v[0], v[1], v[2]), row);
    }
    if !r.0.is_empty() {
        return Err("恒星熔炉存档尾部多余".into());
    }
    Ok(out)
}
