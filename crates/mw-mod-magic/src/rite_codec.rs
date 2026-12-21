//! 仪式祭台的二进制存档：版本、环境储量（规则库自带的快照）、供奉物、启动记录。

use crate::rite_altar::RiteAltar;
use mw_rites::{EnvAltar, RiteState};
use std::collections::BTreeMap;

const VERSION: u8 = 1;

fn put_str(out: &mut Vec<u8>, s: &str) {
    out.extend((s.len() as u16).to_le_bytes());
    out.extend(s.as_bytes());
}

pub(crate) fn encode_altar(a: &RiteAltar) -> Vec<u8> {
    let mut out = vec![VERSION];
    let env = a.env.to_bytes();
    out.extend((env.len() as u32).to_le_bytes());
    out.extend(env);
    out.push(a.offerings.len() as u8);
    for (item, n) in &a.offerings {
        put_str(&mut out, item);
        out.extend(n.to_le_bytes());
    }
    out.extend(a.launched.to_le_bytes());
    match &a.last {
        Some(r) => {
            out.push(1);
            put_str(&mut out, r);
        }
        None => out.push(0),
    }
    out
}

struct Reader<'a>(&'a [u8]);

impl Reader<'_> {
    fn take(&mut self, n: usize) -> Result<&[u8], String> {
        if self.0.len() < n {
            return Err("存档过短".into());
        }
        let (a, b) = self.0.split_at(n);
        self.0 = b;
        Ok(a)
    }
    fn u8(&mut self) -> Result<u8, String> {
        Ok(self.take(1)?[0])
    }
    fn u32(&mut self) -> Result<u32, String> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }
    fn string(&mut self) -> Result<String, String> {
        let n = u16::from_le_bytes(self.take(2)?.try_into().unwrap());
        let s = std::str::from_utf8(self.take(usize::from(n))?).map_err(|_| "文本无效")?;
        if !mw_runtime::valid_id(s) {
            return Err("标识无效".into());
        }
        Ok(s.to_owned())
    }
}

pub(crate) fn decode_altar(bytes: &[u8]) -> Result<RiteAltar, String> {
    let mut r = Reader(bytes);
    if r.u8()? != VERSION {
        return Err("存档版本不符".into());
    }
    let len = r.u32()? as usize;
    let env = EnvAltar::from_bytes(r.take(len)?)?;
    let mut offerings = BTreeMap::new();
    for _ in 0..r.u8()? {
        let item = r.string()?;
        let n = r.u32()?;
        if n == 0 || offerings.insert(item, n).is_some() {
            return Err("供奉物无效".into());
        }
    }
    let launched = r.u32()?;
    let last = match r.u8()? {
        0 => None,
        1 => Some(r.string()?),
        _ => return Err("记录标记无效".into()),
    };
    if !r.0.is_empty() {
        return Err("存档有多余字节".into());
    }
    Ok(RiteAltar {
        env,
        offerings,
        launched,
        last,
    })
}
